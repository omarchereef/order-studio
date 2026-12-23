//! The settings window: name, currency, language, theme, the data, and the connection with Claude.
use dioxus_native::prelude::*;

use super::ctx::*;
use super::kit::*;
use crate::{connect, store, tr};

#[component]
pub fn Settings(onclose: EventHandler<()>) -> Element {
    let form = use_form(|| SETTINGS.peek().clone());
    let mut old = use_signal(|| "D:\\Home\\Coding Projects\\Ordio\\Order Studio\\server".to_owned());
    let folder = with_session(|s| s.paths.data.display().to_string());
    let sign = Some(form.text("currency")).filter(|c| !c.is_empty()).unwrap_or("$".into());
    let import = move |_| {
        let from = old();
        ask(t("importOrdioQ"), t("importOrdioMsg"), t("import"), false, move || {
            let done = with_session(|s| store::import::run(&mut s.db, &s.paths, &from));
            if let Some((n, _)) = shown(done) { bump(); toast(tr!("importDone", n = n)); onclose.call(()); }
        });
    };
    rsx! {
        Modal { size: "sm", icon: "settings", title: t("settings"), subtitle: t("settingsSub"), onclose,
            footer: rsx! {
                button { class: "btn btn-soft", onclick: move |_| onclose.call(()), {t("cancel")} }
                button { class: "btn btn-primary", onclick: move |_| { save_settings(form.all()); onclose.call(()); }, {t("save")} }
            },
            div { class: "space-y-5 pt-2",
                Field { label: t("yourName"), hint: t("yourNameHint"), Input { form, name: "name", placeholder: "Omar" } }
                div { class: "grid grid-cols-[1fr_auto] gap-3 items-end",
                    Field { label: t("currency"), Input { form, name: "currency", placeholder: "$ / TND / €" } }
                    Segmented { value: form.text("position"), onchange: move |v: String| form.set("position", v), options: vec![opt("before", format!("{sign}100")), opt("after", format!("100 {sign}"))] }
                }
                Field { label: t("language"), Segmented { grow: true, class: "w-full", value: lang(), onchange: move |v: String| set_lang(&v), options: LANGUAGES.iter().map(|l| opt(l.0, l.1)).collect::<Vec<_>>() } }
                Field { label: t("appearance"), Segmented { grow: true, class: "w-full", value: if dark() { "dark" } else { "light" }, onchange: move |v| set_dark(v == "dark"), options: vec![opt_icon("light", t("light"), "sun"), opt_icon("dark", t("dark"), "moon")] } }
                div { class: "pt-4 border-t border-line/60 space-y-4",
                    p { class: "kicker", {t("yourData")} }
                    div { class: "flex items-center gap-2 p-2 ps-3 rounded-xl bg-soft",
                        span { class: "flex-1 min-w-0 font-mono text-[11px] text-ink-2 truncate", dir: "ltr", "{folder}" }
                        button { class: "btn btn-soft btn-sm", onclick: move |_| open_path(&with_session(|s| s.paths.data.clone())), Icon { n: "folder-open", s: 13.0 } {t("open")} }
                    }
                    Field { label: t("importOrdio"), hint: t("importOrdioHint"),
                        div { class: "flex gap-2",
                            TextBox { value: old(), onchange: move |v| old.set(v), dir: "ltr", class: "field font-mono text-[12px]" }
                            BrowseButton { onpick: move |v| old.set(v) }
                            button { class: "btn btn-soft h-11 shrink-0", disabled: old.read().trim().is_empty(), onclick: import, Icon { n: "download", s: 15.0 } {t("import")} }
                        }
                    }
                    Claude {}
                    div { class: "flex items-center justify-between gap-3",
                        p { class: "text-[11px] text-ink-3", {concat!("Order Studio ", env!("CARGO_PKG_VERSION"))} }
                        button { class: "btn btn-soft btn-sm", onclick: move |_| { onclose.call(()); super::updates::open(); }, Icon { n: "download", s: 13.0 } {t("checkUpdates")} }
                    }
                }
            }
        }
    }
}

/// Choose a folder of the computer.
#[component]
pub fn BrowseButton(onpick: EventHandler<String>) -> Element {
    rsx! {
        button { class: "btn btn-soft h-11 shrink-0",
            onclick: move |_| { spawn(async move { if let Some(f) = rfd::AsyncFileDialog::new().pick_folder().await { onpick.call(f.path().display().to_string()) } }); },
            {t("browse")}
        }
    }
}

#[component]
fn Claude() -> Element {
    let mut again = use_signal(|| 0);
    let st = use_memo(move || { again(); let s = with_session(|s| connect::status(&s.paths)); (s.connected, s.up_to_date, format!("{:#}", s.snippet), s.file.display().to_string()) });
    let (connected, fresh, snippet, file) = st();
    let mut done = move |r: crate::fail::Res<()>, msg: &str| if shown(r).is_some() { toast(t(msg)); again += 1; };
    rsx! {
        div { class: "rounded-2xl ring-1 ring-line/70 p-4 space-y-3",
            div { class: "flex items-start gap-3",
                span { class: "w-10 h-10 rounded-xl grid place-items-center shrink-0", class: if connected { "bg-ok/15 text-ok" } else { "bg-brand-soft text-brand-ink" }, Icon { n: if connected { "check-circle-2" } else { "plug" }, s: 18.0 } }
                div { class: "flex-1 min-w-0",
                    p { class: "font-bold text-ink text-sm", {t("claudeConnect")} }
                    p { class: "text-[12px] text-ink-3 leading-relaxed", {t(if !connected { "claudeConnectHint" } else if fresh { "claudeConnected" } else { "claudeOutdated" })} }
                }
            }
            div { class: "flex flex-wrap gap-2",
                button { class: "btn btn-primary btn-sm", onclick: move |_| done(with_session(|s| connect::connect(&s.paths)), "claudeInstalled"), Icon { n: "plug", s: 13.0 } {t(if connected { "claudeUpdate" } else { "claudeConnectBtn" })} }
                button { class: "btn btn-soft btn-sm", onclick: move |_| { copy_text(&snippet); toast(t("copied")); }, Icon { n: "copy", s: 13.0 } {t("copyConfig")} }
                if connected { button { class: "btn btn-ghost btn-sm text-bad", onclick: move |_| done(connect::disconnect(), "claudeRemoved"), Icon { n: "unplug", s: 13.0 } {t("disconnect")} } }
            }
            p { class: "text-[11px] text-ink-3 leading-relaxed", {t("claudeRestart")} }
            p { class: "font-mono text-[10.5px] text-ink-3 truncate", dir: "ltr", "{file}" }
        }
    }
}
