//! What every screen shares: the data in use, the language, the theme, where we are, messages and questions.
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::LazyLock;
use std::time::Duration;

use dioxus_native::prelude::*;
use serde_json::{Value, json};

use crate::db::Db;
use crate::fail::Res;
use crate::session::Session;
use crate::value::{Get, Row};
use crate::{store, workspaces};

/// A shared, read-only row.
pub type R = Rc<Row>;
pub type Rows = Rc<Vec<R>>;

/* ── Data ─────────────────────────────────────────── */

thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
    static PREFS: RefCell<Row> = RefCell::default();
}

/// Goes up each time the data changes; everything drawn from the data follows it.
static VERSION: GlobalSignal<u64> = Signal::global(|| 0);
pub static REGISTRY: GlobalSignal<Value> = Signal::global(|| with_session(|s| s.registry.clone()));

pub fn start(session: Session) {
    PREFS.set(crate::prefs::load(&session.paths));
    SESSION.set(Some(session));
}

pub fn with_session<T>(f: impl FnOnce(&mut Session) -> T) -> T {
    SESSION.with_borrow_mut(|s| f(s.as_mut().expect("the session is open")))
}

/// The data changed: draw again.
pub fn bump() {
    *VERSION.write() += 1;
}

/// Read the data while drawing: the component is drawn again when it changes.
pub fn read<T: Default>(f: impl FnOnce(&Db) -> Res<T>) -> T {
    VERSION.read();
    with_session(|s| f(&s.db)).unwrap_or_default()
}

/// Read once, without following the changes.
pub fn read_now<T>(f: impl FnOnce(&Db) -> Res<T>) -> Option<T> {
    shown(with_session(|s| f(&s.db)))
}

/// Change the data. A problem is shown to the person and nothing is saved.
pub fn write<T>(f: impl FnOnce(&Db) -> Res<T>) -> Option<T> {
    let out = with_session(|s| s.write(f));
    bump();
    shown(out)
}

/// The value, or a message about what went wrong.
pub fn shown<T>(r: Res<T>) -> Option<T> {
    r.map_err(|e| toast_error(e.0)).ok()
}

fn rows(list: Vec<Row>) -> Rows {
    Rc::new(list.into_iter().map(Rc::new).collect())
}

// each has a name: without one, lists made by the same line of code would share one place
macro_rules! lists {
    ($($(#[$doc:meta])* $name:ident, $memo:ident, $load:expr;)*) => {$(
        static $memo: GlobalMemo<Rows> = GlobalMemo::with_name(|| rows(read($load)), stringify!($name));
        $(#[$doc])*
        pub fn $name() -> Rows { $memo.read().clone() }
    )*};
}
lists! {
    clients, CLIENTS, store::clients::all;
    /// With their client, tasks and progress
    projects, PROJECTS, store::projects::all;
    /// With their project and client
    tasks, TASKS, store::tasks::all;
    payments, PAYMENTS, store::money::all;
    notes, NOTES, store::notes::all;
    boards, BOARDS, store::boards::all;
    invoices, INVOICES, store::invoices::all;
    content, CONTENT, |db| store::modules::all(db, store::modules::Module::Content);
    products, PRODUCTS, |db| store::modules::all(db, store::modules::Module::Products);
    orders, ORDERS, |db| store::modules::all(db, store::modules::Module::Orders);
    expenses, EXPENSES, |db| store::modules::all(db, store::modules::Module::Expenses);
}

/// The rows of a list kept inside a row (`tasks` of a project, `cards` of a list…).
pub fn children(row: &Row, key: &str) -> Vec<R> {
    row.v(key).as_array().into_iter().flatten().filter_map(|v| v.as_object().cloned().map(Rc::new)).collect()
}

pub fn find(list: &Rows, id: i64) -> Option<R> {
    list.iter().find(|r| r.id() == id).cloned()
}

/// Notice what Claude, or another copy of the app, changed in the data files.
pub async fn watch_changes() {
    let stamp = || {
        with_session(|s| {
            let version = s.db.count("PRAGMA data_version", &[]).unwrap_or(0);
            let registry = std::fs::metadata(s.paths.data.join("workspaces.json")).and_then(|m| m.modified()).ok();
            (version, registry)
        })
    };
    let mut last = stamp();
    loop {
        sleep(1000).await;
        let now = stamp();
        if now != last {
            reload_session();
            last = stamp();
        }
    }
}

pub fn reload_session() {
    let registry = with_session(|s| s.refresh().map(|()| s.registry.clone()));
    if let Some(r) = shown(registry) {
        *REGISTRY.write() = r;
    }
    bump();
}

pub fn switch_workspace(id: &str) {
    if shown(with_session(|s| s.switch(id))).is_some() {
        reload_session();
        go("/");
    }
}

/// Change the list of workspaces.
pub fn edit_workspaces<T>(f: impl FnOnce(&crate::paths::Paths) -> Res<T>) -> Option<T> {
    let out = shown(with_session(|s| f(&s.paths)));
    reload_session();
    out
}

pub fn workspace() -> Row {
    let reg = REGISTRY.read();
    let active = workspaces::active(&reg);
    let list = reg["list"].as_array().into_iter().flatten().filter_map(Value::as_object);
    list.into_iter().find(|w| w.s("id") == active).cloned().unwrap_or_default()
}

/* ── Preferences: small choices of the interface, kept in data/prefs.json ── */

pub fn pref(key: &str) -> Value {
    PREFS.with_borrow(|p| p.v(key).clone())
}

pub fn set_pref(key: &str, value: impl Into<Value>) {
    let value = value.into();
    if pref(key) == value {
        return;
    }
    let all = PREFS.with_borrow_mut(|p| {
        if value.is_null() { p.remove(key); } else { p.insert(key.to_owned(), value); }
        Value::Object(p.clone())
    });
    let file = with_session(|s| s.paths.data.join("prefs.json"));
    if let Err(e) = crate::paths::write_atomic(&file, format!("{all:#}").as_bytes()) {
        toast_error(e.to_string());
    }
}

/// A piece of state that is remembered between runs.
#[derive(Clone, Copy, PartialEq)]
pub struct Kept {
    key: &'static str,
    value: Signal<Value>,
}
impl Kept {
    pub fn get(&self) -> Value {
        self.value.read().clone()
    }
    pub fn set(mut self, v: impl Into<Value>) {
        let v = v.into();
        set_pref(self.key, v.clone());
        self.value.set(v);
    }
    pub fn text(&self) -> String {
        self.value.read().as_str().unwrap_or("").to_owned()
    }
    pub fn on(&self) -> bool {
        crate::value::truthy(&self.value.read())
    }
}
pub fn use_kept(key: &'static str, default: impl Into<Value>) -> Kept {
    let value = use_signal(|| Some(pref(key)).filter(|v| !v.is_null()).unwrap_or_else(|| default.into()));
    Kept { key, value }
}

/* ── Language ───────────────────────────────────────── */

pub const LANGUAGES: [(&str, &str, &str); 3] = [("en", "English", "EN"), ("fr", "Français", "FR"), ("ar", "العربية", "ع")];

static TEXTS: LazyLock<HashMap<&str, HashMap<String, String>>> = LazyLock::new(|| {
    let parse = |s| serde_json::from_str(s).expect("the translations are valid JSON");
    HashMap::from([
        ("en", parse(include_str!("../../assets/i18n/en.json"))),
        ("fr", parse(include_str!("../../assets/i18n/fr.json"))),
        ("ar", parse(include_str!("../../assets/i18n/ar.json"))),
    ])
});

static LANG: GlobalSignal<&'static str> = Signal::global(|| known_lang(pref("os-lang").as_str().unwrap_or("en")));

fn known_lang(code: &str) -> &'static str {
    LANGUAGES.iter().map(|l| l.0).find(|l| *l == code).unwrap_or("en")
}
pub fn lang() -> &'static str {
    *LANG.read()
}
pub fn set_lang(code: &str) {
    set_pref("os-lang", code);
    *LANG.write() = known_lang(code);
}
pub fn rtl() -> bool {
    lang() == "ar"
}

/// The text with this key in the person's language (or in English, or the key itself).
pub fn t(key: &str) -> String {
    TEXTS[lang()].get(key).or_else(|| TEXTS["en"].get(key)).map_or(key, String::as_str).to_owned()
}

/// `tr!("tasksDue", n = 5)` replaces `{n}` in the text.
#[macro_export]
macro_rules! tr {
    ($key:expr $(, $name:ident = $value:expr)* $(,)?) => {
        $crate::ui::ctx::t($key)$(.replace(concat!("{", stringify!($name), "}"), &$value.to_string()))*
    };
}

/* ── Theme and settings ─────────────────────────────── */

static DARK: GlobalSignal<bool> = Signal::global(|| pref("os-theme") == "dark");
pub fn dark() -> bool {
    *DARK.read()
}
pub fn set_dark(on: bool) {
    set_pref("os-theme", if on { "dark" } else { "light" });
    *DARK.write() = on;
}

/// Name, currency and its position
pub static SETTINGS: GlobalSignal<Row> = Signal::global(|| {
    let mut s = crate::row! { "name": "", "currency": "$", "position": "before" };
    s.extend(pref("os-settings").as_object().cloned().unwrap_or_default());
    s
});
pub fn save_settings(patch: Row) {
    SETTINGS.write().extend(patch);
    set_pref("os-settings", SETTINGS.peek().clone());
}

/* ── Where we are ───────────────────────────────────── */

static HISTORY: GlobalSignal<Vec<String>> = Signal::global(|| vec!["/".to_owned()]);

/// The current address: `/projects/3?tab=files`
pub fn route() -> String {
    HISTORY.read().last().cloned().unwrap_or_default()
}
pub fn go(to: impl Into<String>) {
    let to = to.into();
    let mut h = HISTORY.write();
    if h.last() != Some(&to) {
        h.push(to);
    }
    if h.len() > 100 {
        h.remove(0);
    }
}
/// Change the current address without a step to go back to.
pub fn replace(to: impl Into<String>) {
    if let Some(last) = HISTORY.write().last_mut() {
        *last = to.into();
    }
}
pub fn back() {
    let mut h = HISTORY.write();
    if h.len() > 1 {
        h.pop();
    } else {
        *h = vec!["/".into()];
    }
}
/// `?name=value` of the current address
pub fn query(name: &str) -> Option<String> {
    let r = route();
    r.split_once('?')?.1.split('&').find_map(|p| p.split_once('=').filter(|(k, _)| *k == name).map(|(_, v)| v.to_owned()))
}

/* ── Messages ───────────────────────────────────────── */

#[derive(Clone, PartialEq)]
pub struct Toast {
    pub id: u64,
    pub text: String,
    pub error: bool,
}
pub static TOASTS: GlobalSignal<Vec<Toast>> = Signal::global(Vec::new);

fn push_toast(text: String, error: bool) {
    let id = next_id();
    TOASTS.write().push(Toast { id, text, error });
    dioxus_native::prelude::dioxus_vdom::spawn_forever(async move {
        sleep(3600).await;
        TOASTS.write().retain(|t| t.id != id);
    });
}
pub fn toast(text: impl Into<String>) {
    push_toast(text.into(), false);
}
pub fn toast_error(text: impl Into<String>) {
    push_toast(text.into(), true);
}

pub fn next_id() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Relaxed)
}

pub async fn sleep(ms: u64) {
    futures_timer::Delay::new(Duration::from_millis(ms)).await;
}

/* ── Questions ──────────────────────────────────────── */

#[derive(Clone)]
pub struct Question {
    pub title: String,
    pub message: String,
    /// The label of the button that says yes
    pub yes: String,
    pub danger: bool,
    pub then: Rc<dyn Fn()>,
}
pub static QUESTION: GlobalSignal<Option<Question>> = Signal::global(|| None);

/// Ask before deleting something.
pub fn ask_delete(title: impl Into<String>, message: impl Into<String>, then: impl Fn() + 'static) {
    *QUESTION.write() = Some(Question { title: title.into(), message: message.into(), yes: t("delete"), danger: true, then: Rc::new(then) });
}
pub fn ask(title: impl Into<String>, message: impl Into<String>, yes: impl Into<String>, danger: bool, then: impl Fn() + 'static) {
    *QUESTION.write() = Some(Question { title: title.into(), message: message.into(), yes: yes.into(), danger, then: Rc::new(then) });
}

/* ── Editors: windows that any screen can open ──────── */

/// `kind`: project, client, task, payment, note, noteView, board, content, product, order, expense
#[derive(Clone, PartialEq)]
pub struct Editor {
    /// Another number is another window, that starts afresh
    pub id: u64,
    pub kind: &'static str,
    /// The row to edit; a new one when there is none
    pub item: Option<R>,
    /// Values a new row starts with
    pub preset: Row,
}
pub static EDITOR: GlobalSignal<Option<Editor>> = Signal::global(|| None);
/// The editor is closed, and still fading out.
pub static EDITOR_LEAVES: GlobalSignal<bool> = Signal::global(|| false);
/// How long a window takes to fade out, in milliseconds
pub const LEAVE: u64 = 150;

fn open_editor(kind: &'static str, item: Option<R>, preset: Row) {
    *EDITOR_LEAVES.write() = false;
    *EDITOR.write() = Some(Editor { id: next_id(), kind, item, preset });
}

pub fn create(kind: &'static str) {
    create_with(kind, Row::new());
}
pub fn create_with(kind: &'static str, preset: Row) {
    open_editor(kind, None, preset);
}
pub fn edit(kind: &'static str, item: &R) {
    open_editor(kind, Some(item.clone()), Row::new());
}
pub fn close_editor() {
    let Some(id) = EDITOR.peek().as_ref().map(|e| e.id) else { return };
    if std::mem::replace(&mut *EDITOR_LEAVES.write(), true) { return; }
    dioxus_native::prelude::dioxus_vdom::spawn_forever(async move {
        sleep(LEAVE).await;
        if *EDITOR_LEAVES.peek() && EDITOR.peek().as_ref().is_some_and(|e| e.id == id) {
            *EDITOR.write() = None;
            *EDITOR_LEAVES.write() = false;
        }
    });
}

/* ── The computer ───────────────────────────────────── */

/// Open a web address in the browser.
pub fn open_url(url: &str) {
    let url = if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mailto:") || url.starts_with("tel:") { url.to_owned() } else { format!("https://{}", url.trim_start_matches('@')) };
    if let Err(e) = webbrowser::open(&url) {
        toast_error(e.to_string());
    }
}

/// Open a folder or a file with the program the computer uses for it.
pub fn open_path(path: &std::path::Path) {
    if !path.exists() {
        return toast_error(t("folderNotFound"));
    }
    let program = if cfg!(windows) { "explorer.exe" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    if let Err(e) = std::process::Command::new(program).arg(path).spawn() {
        toast_error(e.to_string());
    }
}
pub fn open_folder(path: &str) {
    open_path(std::path::Path::new(path.trim().trim_matches('"')));
}

pub fn copy_text(text: &str) {
    if let Some(shell) = try_consume_context::<std::sync::Arc<dyn blitz_traits::shell::ShellProvider>>() {
        let _ = shell.set_clipboard_text(text.to_owned());
    }
}

/// The stored value of a remembered choice, as text.
pub fn json_ids(ids: &[i64]) -> Value {
    json!(ids)
}
