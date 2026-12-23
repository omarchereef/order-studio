//! The window: Dioxus components drawn by Blitz, a Rust engine for HTML and CSS. There is no browser inside.
//!
//! * [`ctx`]: what the screens share (data, language, theme, address, messages)
//! * [`kit`]: buttons, menus, windows, form fields…
//! * `assets/style`: the design, as Tailwind CSS
pub mod boards;
pub mod clients;
pub mod collection;
pub mod ctx;
pub mod dashboard;
pub mod drag;
pub mod finance;
pub mod fmt;
pub mod images;
pub mod invoices;
pub mod kit;
pub mod lists;
pub mod map;
mod modules;
pub mod notes;
pub mod palette;
pub mod projects;
pub mod settings;
pub mod shell;
pub mod spaces;
pub mod tasks;
mod updates;
pub mod window;

use dioxus_native::{DioxusDocument, prelude::*};

use crate::session::Session;

const STYLE: &str = include_str!("../../assets/style/app.css");
const FONTS: [&[u8]; 9] = [
    include_bytes!("../../assets/fonts/Inter-400.ttf"),
    include_bytes!("../../assets/fonts/Inter-500.ttf"),
    include_bytes!("../../assets/fonts/Inter-600.ttf"),
    include_bytes!("../../assets/fonts/Inter-700.ttf"),
    include_bytes!("../../assets/fonts/Manrope-700.ttf"),
    include_bytes!("../../assets/fonts/Manrope-800.ttf"),
    include_bytes!("../../assets/fonts/NotoKufiArabic-400.ttf"),
    include_bytes!("../../assets/fonts/NotoKufiArabic-600.ttf"),
    include_bytes!("../../assets/fonts/NotoKufiArabic-800.ttf"),
];

/// The fonts of the computer, and ours.
pub fn fonts() -> blitz_dom::FontContext {
    let mut fonts = blitz_dom::FontContext::default();
    for f in FONTS {
        fonts.collection.register_fonts(f.to_vec().into(), None);
    }
    fonts
}

/// The document of the app, ready to be shown in a window (or drawn without one, by the tests).
pub fn document(session: Session, net: std::sync::Arc<dyn blitz_traits::net::NetProvider>) -> DioxusDocument {
    ctx::start(session);
    let vdom = VirtualDom::new(shell::App);
    let mut doc = DioxusDocument::new(
        vdom,
        blitz_dom::DocumentConfig {
            net_provider: Some(net),
            html_parser_provider: Some(std::sync::Arc::new(blitz_html::HtmlProvider)),
            font_ctx: Some(fonts()),
            ..Default::default()
        },
    );
    doc.create_head_element("style", &[], &Some(STYLE.to_owned()));
    doc
}
