//! Workspaces: the switcher of the side bar and the window to add or change one.
use dioxus_native::prelude::*;
use serde_json::{Value, json};

use super::ctx::*;
use super::kit::*;
use super::lists::*;
use crate::value::{Get, Row};
use crate::{row, tr, workspaces};

#[component]
pub fn WsIcon(#[props(into)] icon: String, #[props(into)] color: String, size: f64, #[props(default = "rounded-xl".to_owned(), into)] class: String) -> Element {
    let icon = WS_ICONS.iter().find(|i| i.0 == icon).map_or("layers", |i| i.1);
    let color = WS_COLORS.iter().find(|c| c.0 == color).unwrap_or(&WS_COLORS[0]).1;
    rsx! { span { class: "shrink-0 grid place-items-center text-white bg-gradient-to-br shadow-soft {color} {class}", style: "width:{size}px;height:{size}px", Icon { n: icon, s: (size * 0.5).round() } } }
}
fn template_of(w: &Row) -> &str {
    Some(w.s("template")).filter(|t| !t.is_empty()).unwrap_or("custom")
}

#[component]
pub fn Switcher(small: bool) -> Element {
    let mut open = use_signal(|| false);
    // None: closed; Some(None): a new one
    let mut editing = use_signal(|| None::<Option<R>>);
    let now = workspace();
    let list: Vec<R> = REGISTRY.read()["list"].as_array().into_iter().flatten().filter_map(|w| w.as_object().cloned().map(R::new)).collect();
    rsx! {
        Popover { open, width: 290.0, wrap: "flex w-full",
            trigger: rsx! {
                button { class: "w-full flex items-center gap-3 p-2 rounded-2xl transition-colors text-start", class: if open() { "bg-card shadow-soft dark:bg-raised" } else { "hover:bg-card/70 dark:hover:bg-raised/50" },
                    WsIcon { icon: now.s("icon"), color: now.s("color"), size: 36.0 }
                    if !small {
                        span { class: "flex-1 min-w-0 leading-tight",
                            span { class: "block text-[10px] font-bold uppercase tracking-[0.16em] text-ink-3", {t("workspace")} }
                            span { class: "block text-[14px] font-bold text-ink truncate", {now.s("name").to_owned()} }
                        }
                        Icon { n: "chevrons-up-down", class: "text-ink-3" }
                    }
                }
            },
            MenuLabel { {t("workspaces")} }
            for w in list {
                {
                    let on = w.s("id") == now.s("id");
                    let id = w.s("id").to_owned();
                    rsx! {
                        div { key: "{id}", class: "group flex items-center gap-2.5 p-1.5 rounded-xl cursor-pointer transition-colors", class: if on { "bg-brand-soft" } else { "hover:bg-raised/70" },
                            onclick: move |_| { open.set(false); if !on { switch_workspace(&id) } },
                            WsIcon { icon: w.s("icon"), color: w.s("color"), size: 30.0 }
                            span { class: "flex-1 min-w-0",
                                span { class: "block text-[13px] font-semibold text-ink truncate", {w.s("name").to_owned()} }
                                span { class: "block text-[11px] text-ink-3 truncate", {t(&format!("tpl_ws_{}", template_of(&w)))} }
                            }
                            button { class: "w-7 h-7 rounded-lg grid place-items-center text-ink-3 opacity-0 group-hover:opacity-100 hover:bg-card hover:text-ink", title: t("edit"),
                                onclick: { let w = w.clone(); move |e: MouseEvent| { e.stop_propagation(); open.set(false); editing.set(Some(Some(w.clone()))); } }, Icon { n: "pencil", s: 13.0 } }
                            if on { Icon { n: "check", s: 15.0, class: "text-brand-ink me-1" } }
                        }
                    }
                }
            }
            MenuSep {}
            button { onclick: move |_| { open.set(false); editing.set(Some(None)); }, class: "w-full flex items-center gap-2.5 px-2.5 h-10 rounded-xl text-[13px] font-semibold text-brand-ink hover:bg-brand-soft transition-colors", Icon { n: "plus" } {t("newWorkspace")} }
        }
        if let Some(item) = editing() { SpaceEditor { item, onclose: move |()| editing.set(None) } }
    }
}

fn look(template: &str) -> &'static Template {
    TEMPLATES.iter().find(|x| x.key == template).unwrap_or(&TEMPLATES[3])
}

/// Template, name, icon, colour, and the sections: shown or not, their order and their names.
#[component]
fn SpaceEditor(item: Option<R>, onclose: EventHandler<()>) -> Element {
    let new = item.is_none();
    let id = item.as_ref().map(|w| w.s("id").to_owned()).unwrap_or_default();
    let name = item.as_ref().map(|w| w.s("name").to_owned()).unwrap_or_default();
    let form = use_form(|| match &item {
        Some(w) => row! {
            "name": w.s("name"), "template": template_of(w), "icon": w.s("icon"), "color": w.s("color"), "modules": sections_of(w),
            "labels": if w.v("labels").is_object() { w.v("labels").clone() } else { json!({}) },
        },
        None => row! { "name": "", "template": "freelance", "icon": "briefcase", "color": "indigo", "modules": template_sections("freelance"), "labels": {} },
    });
    let shown: Vec<String> = form.get("modules").as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
    let mut order = shown.clone();
    order.extend(SECTIONS.iter().map(|s| s.key.to_owned()).filter(|k| !shown.contains(k)));
    let pick = move |key: &'static str| {
        let x = look(key);
        for (k, v) in row! { "template": key, "icon": x.icon, "color": x.color, "modules": x.sections, "labels": {} } { form.set(&k, v) }
        if form.text("name").is_empty() { form.set("name", t(&format!("tpl_ws_{key}"))) }
    };
    let save = { let id = id.clone(); move |_| {
        let mut data = form.all();
        let name = data.s("name").trim().to_owned();
        if name.is_empty() { return toast_error(t("nameRequired")); }
        data.insert("name".into(), name.into());
        let data = Value::Object(data);
        let done = if new { edit_workspaces(|p| workspaces::create(p, &data)) } else { edit_workspaces(|p| workspaces::update(p, &id, &data)) };
        if let Some(w) = done {
            if new { switch_workspace(w["id"].as_str().unwrap_or(workspaces::MAIN)) }
            toast(t("saved"));
            onclose.call(());
        }
    } };
    let delete = { let id = id.clone(); move |_| {
        let id = id.clone();
        ask_delete(t("deleteWorkspace"), tr!("deleteWorkspaceMsg", name = name), move || {
            if workspace().s("id") == id { switch_workspace(workspaces::MAIN) }
            if edit_workspaces(|p| workspaces::remove(p, &id)).is_some() { onclose.call(()) }
        });
    } };
    let fake = row! { "template": form.text("template"), "labels": form.get("labels") };
    let step = "w-6 h-4 grid place-items-center text-ink-3 hover:text-ink disabled:opacity-20";
    rsx! {
        Modal { size: "lg", title: t(if new { "newWorkspace" } else { "editWorkspace" }), subtitle: t("workspaceSub"), onclose,
            footer: rsx! {
                if !new && id != workspaces::MAIN { button { class: "btn btn-ghost text-bad me-auto", onclick: delete, Icon { n: "trash-2", s: 15.0 } {t("delete")} } }
                button { class: "btn btn-soft", onclick: move |_| onclose.call(()), {t("cancel")} }
                button { class: "btn btn-primary", onclick: save, Icon { n: "save" } {t(if new { "createWorkspace" } else { "save" })} }
            },
            div { class: "space-y-6 pt-2",
                if new {
                    div { class: "grid grid-cols-2 gap-3",
                        for x in &TEMPLATES {
                            button { key: "{x.key}", onclick: move |_| pick(x.key), class: "flex items-start gap-3 p-3.5 rounded-2xl text-start transition-all", class: if form.text("template") == x.key { "bg-brand-soft ring-2 ring-brand/50" } else { "bg-soft hover:bg-raised" },
                                WsIcon { icon: x.icon, color: x.color, size: 40.0 }
                                span { class: "min-w-0", span { class: "block font-bold text-ink text-sm", {t(&format!("tpl_ws_{}", x.key))} } span { class: "block text-[12px] text-ink-3 leading-snug mt-0.5", {t(&format!("tpl_ws_{}_desc", x.key))} } }
                            }
                        }
                    }
                }
                div { class: "grid grid-cols-[1fr_auto] gap-4 items-end",
                    Field { label: t("workspaceName"), Input { form, name: "name", class: "text-base font-semibold", placeholder: t(&format!("tpl_ws_{}", form.text("template"))) } }
                    WsIcon { icon: form.text("icon"), color: form.text("color"), size: 48.0, class: "rounded-2xl" }
                }
                div { class: "grid grid-cols-2 gap-4",
                    Field { label: t("icon"),
                        div { class: "flex flex-wrap gap-1.5",
                            for (key, icon) in WS_ICONS { button { key: "{key}", onclick: move |_| form.set("icon", key), class: "w-9 h-9 rounded-xl grid place-items-center transition-colors", class: if form.text("icon") == key { "bg-brand text-brand-on" } else { "bg-soft text-ink-2 hover:bg-raised" }, Icon { n: icon } } }
                        }
                    }
                    Field { label: t("color"),
                        div { class: "flex flex-wrap gap-2",
                            for (key, gradient) in WS_COLORS {
                                button { key: "{key}", onclick: move |_| form.set("color", key), class: "w-10 h-9 rounded-xl bg-gradient-to-br grid place-items-center {gradient}", class: if form.text("color") == key { "ring-2 ring-brand ring-offset-2 ring-offset-card" },
                                    if form.text("color") == key { Icon { n: "check", s: 15.0, class: "text-white" } }
                                }
                            }
                        }
                    }
                }
                div {
                    p { class: "kicker mb-1", {t("sections")} }
                    p { class: "text-[12px] text-ink-3 mb-3", {t("sectionsHint")} }
                    div { class: "space-y-1.5",
                        for k in order {
                            {
                                let at = shown.iter().position(|x| *x == k);
                                let on = at.is_some();
                                let swap = { let shown = shown.clone(); move |by: isize| {
                                    let (Some(i), mut list) = (at, shown.clone()) else { return };
                                    if let Some(j) = i.checked_add_signed(by).filter(|j| *j < list.len()) { list.swap(i, j); form.set("modules", list); }
                                } };
                                let flip = { let (k, mut list) = (k.clone(), shown.clone()); move |_| { if on { list.retain(|x| *x != k) } else { list.push(k.clone()) } form.set("modules", list.clone()); } };
                                let rename = { let k = k.clone(); move |v: String| { let mut l = form.get("labels"); l[k.as_str()] = v.into(); form.set("labels", l); } };
                                let text = form.get("labels")[&k].as_str().map_or_else(|| label_in(&fake, &k), str::to_owned);
                                rsx! {
                                    div { key: "{k}", class: "flex items-center gap-2 p-1.5 ps-2 rounded-xl transition-opacity", class: if on { "bg-soft" } else { "bg-soft/40 opacity-60" },
                                        div { class: "flex flex-col",
                                            button { disabled: !on, class: step, onclick: { let swap = swap.clone(); move |_| swap(-1) }, Icon { n: "chevron-up", s: 14.0 } }
                                            button { disabled: !on, class: step, onclick: move |_| swap(1), Icon { n: "chevron-down", s: 14.0 } }
                                        }
                                        Icon { n: section_of(&k).map_or("", |s| s.icon), class: "text-ink-2 shrink-0" }
                                        TextBox { value: text, onchange: rename, class: "flex-1 min-w-0 h-8 px-2 rounded-lg bg-transparent hover:bg-card focus:bg-card text-sm font-semibold text-ink outline-none" }
                                        button { disabled: k == "dashboard", onclick: flip, class: "w-8 h-8 rounded-lg grid place-items-center hover:bg-card disabled:opacity-40", class: if on { "text-brand-ink" } else { "text-ink-3" }, Icon { n: if on { "eye" } else { "eye-off" }, s: 15.0 } }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
