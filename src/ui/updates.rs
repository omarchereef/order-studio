//! New versions: the button in the top bar, the message at the top right, and the window that installs them.
use std::path::PathBuf;

use dioxus_native::prelude::dioxus_vdom::spawn_forever;
use dioxus_native::prelude::*;
use futures_channel::{mpsc, oneshot};
use futures_util::StreamExt;

use super::ctx::*;
use super::kit::*;
use super::window;
use crate::fail::Res;
use crate::tr;
use crate::update::{self, Release};

const CHECK_EVERY: u64 = 6 * 60 * 60 * 1000;

#[derive(Clone, PartialEq)]
enum State {
    Idle,
    Checking,
    Downloading(u8),
    Ready(PathBuf),
    Failed(String),
}

static LATEST: GlobalSignal<Option<Release>> = Signal::global(|| None);
static STATE: GlobalSignal<State> = Signal::global(|| State::Idle);
static OPEN: GlobalSignal<bool> = Signal::global(|| false);

/// The release to install, when it is newer than this version.
pub fn available() -> Option<Release> {
    LATEST.read().clone().filter(Release::is_new)
}
pub fn open() {
    *OPEN.write() = true;
    if LATEST.peek().is_none() && *STATE.peek() != State::Checking { check(); }
}

/// Run something slow away from the interface.
async fn apart<T: Send + 'static>(f: impl FnOnce() -> Res<T> + Send + 'static) -> Res<T> {
    let (tell, told) = oneshot::channel();
    std::thread::spawn(move || tell.send(f()));
    told.await.unwrap_or_else(|_| Err("Stopped".into()))
}

/// Look for a new version a little after the start, then every six hours.
pub async fn watch() {
    if cfg!(debug_assertions) { return; }
    sleep(8000).await;
    loop {
        // no connection: try again later, in silence
        if let Ok(found) = apart(update::latest).await && found != *LATEST.peek() {
            *LATEST.write() = found;
            if available().is_some() { window::call_attention(); }
        }
        sleep(CHECK_EVERY).await;
    }
}

fn check() {
    *STATE.write() = State::Checking;
    spawn_forever(async {
        let found = apart(update::latest).await;
        *STATE.write() = match found {
            Ok(r) => { *LATEST.write() = r; State::Idle }
            Err(e) => State::Failed(e.0),
        };
    });
}

fn download(release: Release) {
    *STATE.write() = State::Downloading(0);
    let (tell, mut told) = mpsc::unbounded();
    spawn_forever(async move { while let Some(percent) = told.next().await { *STATE.write() = State::Downloading(percent); } });
    spawn_forever(async move {
        let done = apart(move || update::download(&release, |percent| { let _ = tell.unbounded_send(percent); })).await;
        *STATE.write() = match done {
            Ok(file) => State::Ready(file),
            Err(e) => State::Failed(e.0),
        };
    });
}

fn install(file: &std::path::Path) {
    if shown(update::install(file)).is_some() { window::close(); }
}

#[component]
pub fn UpdateBadge() -> Element {
    let Some(r) = available() else { return VNode::empty() };
    rsx! {
        button { onclick: |_| open(), class: "h-9 px-3 rounded-xl bg-brand text-brand-on text-xs font-bold flex items-center gap-1.5 shadow-glow hover:brightness-110 transition fade-in", title: t("updateAvailable"),
            Icon { n: "arrow-down-to-line", s: 14.0 } {tr!("updateTo", v = r.version)}
        }
    }
}

/// Shown once for each version.
#[component]
pub fn UpdateToast() -> Element {
    let gone = use_kept("os-update-dismissed", "");
    let Some(r) = available().filter(|r| r.version != gone.text()) else { return VNode::empty() };
    let version = r.version.clone();
    let dismiss = use_callback(move |()| gone.set(version.clone()));
    rsx! {
        div { class: "fixed top-14 end-5 z-[88] w-[340px] rounded-2xl bg-card shadow-pop ring-1 ring-brand/30 p-4 update-toast",
            div { class: "flex items-start gap-3",
                span { class: "w-10 h-10 rounded-xl bg-brand text-brand-on grid place-items-center shrink-0", Icon { n: "sparkles", s: 18.0 } }
                div { class: "flex-1 min-w-0",
                    p { class: "font-bold text-ink text-sm", {t("updateAvailable")} }
                    p { class: "text-[12px] text-ink-3 mt-0.5", "Order Studio {r.version}" }
                    div { class: "flex gap-2 mt-3",
                        button { onclick: move |_| { dismiss.call(()); open(); }, class: "btn btn-primary btn-sm", Icon { n: "arrow-down-to-line", s: 13.0 } {t("updateNow")} }
                        button { onclick: move |_| dismiss.call(()), class: "btn btn-ghost btn-sm", {t("later")} }
                    }
                }
            }
        }
    }
}

#[component]
pub fn UpdateWindow() -> Element {
    if !OPEN() { return VNode::empty() }
    let state = STATE();
    let release = available();
    let downloading = matches!(state, State::Downloading(_));
    let busy = downloading || state == State::Checking;
    let spinner = |on: bool| if on { "animate-spin" } else { "" };
    rsx! {
        Modal { size: "sm", icon: "sparkles", title: t("updates"), subtitle: concat!("Order Studio ", env!("CARGO_PKG_VERSION")), onclose: move |()| if !downloading { *OPEN.write() = false },
            div { class: "pt-2 space-y-4",
                match &state {
                    State::Checking => rsx! { p { class: "flex items-center gap-2 text-sm text-ink-2", Icon { n: "loader-2", class: "animate-spin" } {t("checkingUpdates")} } },
                    State::Failed(problem) => rsx! { p { class: "text-sm text-bad", "{problem}" } },
                    State::Idle if release.is_none() => rsx! { p { class: "flex items-center gap-2 text-sm text-ok font-semibold", Icon { n: "check-circle-2", s: 17.0 } {t("upToDate")} } },
                    _ => rsx! {},
                }
                if let Some(r) = &release {
                    div { class: "rounded-2xl bg-brand-soft/60 p-4",
                        p { class: "font-display font-extrabold text-ink text-lg", {tr!("updateTo", v = r.version)} }
                        if !r.notes.is_empty() { p { class: "text-[13px] text-ink-2 mt-2 whitespace-pre-wrap leading-relaxed max-h-48 overflow-y-auto", "{r.notes}" } }
                        button { onclick: { let page = r.page.clone(); move |_| open_url(if page.is_empty() { update::PAGE } else { &page }) }, class: "mt-2 text-xs font-semibold text-brand-ink inline-flex items-center gap-1 hover:underline", Icon { n: "external-link", s: 12.0 } "GitHub" }
                    }
                }
                if let State::Downloading(percent) = state { div { Progress { value: f64::from(percent), height: "h-2" } p { class: "text-xs text-ink-3 mt-1.5", {t("downloading")} " {percent}%" } } }
                div { class: "flex flex-wrap gap-2 justify-end pt-1",
                    button { onclick: |_| check(), disabled: busy, class: "btn btn-soft", Icon { n: "refresh-cw", s: 15.0, class: spinner(state == State::Checking) } {t("checkUpdates")} }
                    if let State::Ready(file) = state {
                        button { onclick: move |_| install(&file), class: "btn btn-primary", Icon { n: "refresh-cw", s: 15.0 } {t("installRestart")} }
                    } else if let Some(r) = release {
                        button { onclick: move |_| download(r.clone()), disabled: downloading, class: "btn btn-primary", Icon { n: if downloading { "loader-2" } else { "arrow-down-to-line" }, s: 15.0, class: spinner(downloading) } {t("downloadUpdate")} }
                    }
                }
                p { class: "text-[11px] text-ink-3", {t("updateDataSafe")} }
            }
        }
    }
}
