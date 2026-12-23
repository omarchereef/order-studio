//! Fixed lists: statuses, kinds of projects, sections, templates of workspaces…
use serde_json::Value;

use super::ctx::{lang, t, workspace};
use crate::value::{Get, Row};

pub const PROJECT_STATUSES: [&str; 5] = ["Active", "Inactive", "Completed", "Postponed", "Canceled"];
pub const CLIENT_STATUSES: [&str; 4] = ["Active", "Inactive", "Potential", "Archived"];
pub const PAYMENT_STATUSES: [&str; 3] = ["Received", "Pending", "Overdue"];
pub const PRIORITIES: [&str; 3] = ["High", "Medium", "Low"];

pub const PLATFORMS: [&str; 7] = ["youtube", "instagram", "tiktok", "facebook", "linkedin", "twitter", "website"];
pub const CONTENT_FORMATS: [&str; 9] = ["Reel", "Short", "Long video", "Post", "Carousel", "Story", "Live", "Podcast", "Article"];
pub const ORDER_STATUSES: [&str; 7] = ["New", "Confirmed", "Shipped", "Delivered", "Paid", "Returned", "Canceled"];
pub const ORDER_CHANNELS: [&str; 8] = ["Facebook", "Instagram", "WhatsApp", "TikTok", "Website", "Shop", "Phone", "Other"];

const DESIGN: &str = "Creative & Design";
const TECH: &str = "Tech & Development";
const WRITING: &str = "Writing & Content";
const MARKETING: &str = "Marketing & Social Media";
const BUSINESS: &str = "Business, Data & Finance";
const AUDIO: &str = "Audio, Music & Voice";
const EMERGING: &str = "AI & Emerging Tech";
/// (value, label, icon, category)
pub const PROJECT_TYPES: [(&str, &str, &str, &str); 36] = [
    ("Graphic Design", "Graphic Design", "palette", DESIGN),
    ("Motion Design", "Motion Design / Animation", "wand-2", DESIGN),
    ("Video Editing", "Video Editing", "video", DESIGN),
    ("UI/UX Design", "UI/UX Design", "layout", DESIGN),
    ("Illustration", "Illustration & Concept Art", "pen-tool", DESIGN),
    ("Web Development", "Web Development", "code", TECH),
    ("Mobile App Development", "Mobile App Development", "smartphone", TECH),
    ("No-Code Development", "No-Code Development", "blocks", TECH),
    ("AI/Automation", "AI / Automation Projects", "bot", TECH),
    ("Game Development", "Game Development", "gamepad-2", TECH),
    ("Copywriting", "Copywriting", "file-edit", WRITING),
    ("Content Writing", "Content Writing / Blogging", "file-text", WRITING),
    ("Scriptwriting", "Scriptwriting", "book-open", WRITING),
    ("Technical Writing", "Technical Writing", "file-text", WRITING),
    ("Ghostwriting", "Ghostwriting", "pen-tool", WRITING),
    ("Social Media Management", "Social Media Management", "share-2", MARKETING),
    ("Digital Marketing", "Digital Marketing", "megaphone", MARKETING),
    ("SEO/SEM", "SEO / SEM Specialist", "search", MARKETING),
    ("Email Marketing", "Email Marketing", "mail", MARKETING),
    ("Brand Strategy", "Brand Strategy & Growth", "target", MARKETING),
    ("Virtual Assistant", "Virtual Assistant (VA)", "users", BUSINESS),
    ("Data Analysis", "Data Analysis / Data Entry", "bar-chart-3", BUSINESS),
    ("Finance Consulting", "Finance Consulting / Bookkeeping", "dollar-sign", BUSINESS),
    ("Project Management", "Project Management", "clipboard-list", BUSINESS),
    ("Customer Support", "Customer Support / Chat Support", "message-square", BUSINESS),
    ("Voice Acting", "Voice Acting / Voice-Over", "mic", AUDIO),
    ("Music Production", "Music Production / Composition", "music", AUDIO),
    ("Sound Design", "Sound Design", "headphones", AUDIO),
    ("Podcast Editing", "Podcast Editing", "radio", AUDIO),
    ("Audiobook Production", "Audiobook Production", "book-open", AUDIO),
    ("Prompt Engineering", "Prompt Engineering", "sparkles", EMERGING),
    ("AI Video Generation", "AI Video & Image Generation", "camera", EMERGING),
    ("Chatbot Development", "Chatbot Developer", "bot", EMERGING),
    ("AR/VR Design", "AR/VR Designer", "box", EMERGING),
    ("Data Labeling", "Data Labeling / AI Training", "database", EMERGING),
    ("3D Modeling", "3D Modeling & Rendering", "box", DESIGN),
];
pub fn type_icon(kind: &str) -> Option<&'static str> {
    PROJECT_TYPES.iter().find(|t| t.0 == kind).map(|t| t.2)
}

pub struct Section {
    pub key: &'static str,
    pub path: &'static str,
    pub icon: &'static str,
    label: &'static str,
}
const fn section(key: &'static str, path: &'static str, icon: &'static str, label: &'static str) -> Section {
    Section { key, path, icon, label }
}
/// Every section the app knows. A workspace shows the ones it enables, in its own order.
pub const SECTIONS: [Section; 13] = [
    section("dashboard", "/", "layout-grid", "dashboard"),
    section("notes", "/notes", "sticky-note", "quickNotes"),
    section("projects", "/projects", "briefcase", "projects"),
    section("content", "/content", "clapperboard", "contentModule"),
    section("boards", "/boards", "kanban", "boards"),
    section("tasks", "/tasks", "list-todo", "tasks"),
    section("clients", "/clients", "users", "clients"),
    section("orders", "/orders", "shopping-bag", "ordersModule"),
    section("products", "/products", "package", "productsModule"),
    section("expenses", "/expenses", "shopping-cart", "expensesModule"),
    section("map", "/map", "waypoints", "workMap"),
    section("finance", "/finance", "wallet", "finance"),
    section("invoices", "/invoices", "receipt-text", "invoices"),
];
pub fn section_of(key: &str) -> Option<&'static Section> {
    SECTIONS.iter().find(|s| s.key == key)
}

pub struct Template {
    pub key: &'static str,
    pub icon: &'static str,
    pub color: &'static str,
    pub sections: &'static [&'static str],
}
pub const TEMPLATES: [Template; 4] = [
    Template { key: "freelance", icon: "briefcase", color: "indigo", sections: &["dashboard", "notes", "projects", "boards", "tasks", "clients", "map", "finance", "invoices"] },
    Template { key: "creator", icon: "clapperboard", color: "rose", sections: &["dashboard", "content", "notes", "boards", "projects", "tasks", "clients", "finance", "invoices"] },
    Template { key: "business", icon: "store", color: "emerald", sections: &["dashboard", "orders", "products", "expenses", "clients", "notes", "boards"] },
    Template { key: "custom", icon: "layers", color: "violet", sections: &["dashboard", "notes", "boards"] },
];
pub fn template_sections(template: &str) -> Vec<String> {
    TEMPLATES.iter().find(|x| x.key == template).unwrap_or(&TEMPLATES[0]).sections.iter().map(|s| (*s).to_owned()).collect()
}
pub const WS_ICONS: [(&str, &str); 18] = [
    ("briefcase", "briefcase"), ("clapperboard", "clapperboard"), ("store", "store"), ("layers", "layers"), ("palette", "palette"), ("rocket", "rocket"),
    ("camera", "camera"), ("heart", "heart"), ("star", "star"), ("globe", "globe"), ("building", "building-2"), ("music", "music"),
    ("school", "graduation-cap"), ("gym", "dumbbell"), ("home", "home"), ("coffee", "coffee"), ("game", "gamepad-2"), ("sparkles", "sparkles"),
];
pub const WS_COLORS: [(&str, &str); 7] = [
    ("indigo", "from-[#6366f1] to-[#3525cd]"), ("violet", "from-[#a855f7] to-[#6d28d9]"), ("rose", "from-[#fb7185] to-[#be123c]"), ("amber", "from-[#fbbf24] to-[#ea580c]"),
    ("emerald", "from-[#34d399] to-[#0f766e]"), ("sky", "from-[#38bdf8] to-[#2563eb]"), ("slate", "from-[#64748b] to-[#1e293b]"),
];

/// The sections a workspace shows, in order.
pub fn sections_of(ws: &Row) -> Vec<String> {
    let own: Vec<String> = ws.v("modules").as_array().into_iter().flatten().filter_map(Value::as_str).filter(|k| section_of(k).is_some()).map(str::to_owned).collect();
    if own.is_empty() { template_sections(ws.s("template")) } else { own }
}
/// Is this section shown in the current workspace?
pub fn has(key: &str) -> bool {
    sections_of(&workspace()).iter().any(|k| k == key)
}

/// The names a template gives to its sections
fn template_label(template: &str, key: &str) -> Option<[&'static str; 3]> {
    Some(match (template, key) {
        ("creator", "clients") => ["Brands", "Marques", "العلامات"],
        ("creator", "projects") => ["Brand deals", "Partenariats", "الشراكات"],
        ("business", "clients") => ["Customers", "Clients", "الزبائن"],
        _ => return None,
    })
}
/// The name of a section in a workspace, which can rename it ("Clients" → "Customers").
pub fn label_in(ws: &Row, key: &str) -> String {
    match &ws.v("labels")[key] {
        Value::String(s) if !s.trim().is_empty() => return s.clone(),
        Value::Object(o) => {
            if let Some(s) = o.get(lang()).or_else(|| o.get("en")).and_then(Value::as_str) {
                return s.to_owned();
            }
        }
        _ => {
            if let Some(l) = template_label(ws.s("template"), key) {
                return l[match lang() { "fr" => 1, "ar" => 2, _ => 0 }].to_owned();
            }
        }
    }
    section_of(key).map(|s| t(s.label)).unwrap_or_default()
}
pub fn label(key: &str) -> String {
    label_in(&workspace(), key)
}
