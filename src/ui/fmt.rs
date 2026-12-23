//! Money, dates and names the way the person reads them.
use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveDateTime, Timelike};

use dioxus_native::prelude::ReadableExt;

use super::ctx::{SETTINGS, lang, t};
use crate::value::Get;

/// 1234567.5 → "1,234,567.5" with the given decimals
pub fn grouped(v: f64, decimals: usize) -> String {
    let s = format!("{:.*}", decimals, v.abs());
    let (int, frac) = s.split_once('.').map_or((s.as_str(), ""), |(a, b)| (a, b));
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    let minus = if v < 0.0 && s.chars().any(|c| ('1'..='9').contains(&c)) { "-" } else { "" };
    if frac.is_empty() { format!("{minus}{out}") } else { format!("{minus}{out}.{frac}") }
}

fn with_currency(s: &str) -> String {
    let set = SETTINGS.read();
    if set.s("position") == "after" { format!("{s} {}", set.s("currency")) } else { format!("{}{s}", set.s("currency")) }
}

pub fn money(v: f64) -> String {
    with_currency(&grouped(v, if v.fract() == 0.0 { 0 } else { 2 }))
}

/// $12.5k, $1.2M
pub fn money_short(v: f64) -> String {
    let short = |v: f64, unit: &str| { let s = format!("{v:.1}"); with_currency(&format!("{}{unit}", s.trim_end_matches(".0"))) };
    match v.abs() {
        a if a >= 1e6 => short(v / 1e6, "M"),
        a if a >= 1e4 => short(v / 1e3, "k"),
        _ => money(v),
    }
}

/// The direction of a text is the one of its first letter.
pub fn direction(text: &str) -> &'static str {
    match text.chars().find(|c| c.is_alphabetic()) {
        Some('\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}') => "rtl",
        _ => "ltr",
    }
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

/// A day ("2026-12-23") or a moment kept in UTC ("2026-12-23 15:04:05")
pub fn parse_date(s: &str) -> Option<NaiveDate> {
    moment(s).map(|m| m.date_naive()).or_else(|| NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok())
}
pub fn moment(s: &str) -> Option<DateTime<Local>> {
    let m = NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").ok()?;
    Some(m.and_utc().with_timezone(&Local))
}
pub fn iso(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

pub fn days_until(s: &str) -> Option<i64> {
    parse_date(s).map(|d| (d - today()).num_days())
}

pub fn month_name(month: u32, long: bool) -> &'static str {
    let names = match (lang(), long) {
        ("ar", _) => ["جانفي", "فيفري", "مارس", "أفريل", "ماي", "جوان", "جويلية", "أوت", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"],
        ("fr", false) => ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."],
        ("fr", true) => ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"],
        (_, false) => ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
        _ => ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
    };
    names[month as usize - 1]
}
/// `day` counts from Monday
pub fn weekday_name(day: u32, long: bool) -> &'static str {
    let names = match (lang(), long) {
        ("ar", _) => ["الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت", "الأحد"],
        ("fr", false) => ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."],
        ("fr", true) => ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"],
        (_, false) => ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
        _ => ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
    };
    names[day as usize]
}

/// Dec 23, 2026
pub fn date(s: &str) -> String {
    parse_date(s).map_or("—".into(), |d| if lang() == "en" { format!("{}, {}", short(d), d.year()) } else { format!("{} {}", short(d), d.year()) })
}
fn short(d: NaiveDate) -> String {
    let m = month_name(d.month(), false);
    if lang() == "en" { format!("{m} {}", d.day()) } else { format!("{} {m}", d.day()) }
}
/// Dec 23
pub fn date_short(s: &str) -> String {
    parse_date(s).map_or("—".into(), short)
}
/// Wednesday, December 23
pub fn date_long(d: NaiveDate) -> String {
    let (w, m) = (weekday_name(d.weekday().num_days_from_monday(), true), month_name(d.month(), true));
    match lang() {
        "en" => format!("{w}, {m} {}", d.day()),
        "ar" => format!("{w}، {} {m}", d.day()),
        _ => format!("{w} {} {m}", d.day()),
    }
}
/// ("DEC", "23")
pub fn month_day(s: &str) -> (String, String) {
    parse_date(s).map_or(("—".into(), "--".into()), |d| (month_name(d.month(), false).to_uppercase(), format!("{:02}", d.day())))
}

pub fn greeting() -> String {
    t(match Local::now().hour() {
        0..12 => "goodMorning",
        12..18 => "goodAfternoon",
        _ => "goodEvening",
    })
}

pub fn initials(name: &str) -> String {
    let s: String = name.split_whitespace().take(2).filter_map(|w| w.chars().next()).flat_map(char::to_uppercase).collect();
    if s.is_empty() { "?".into() } else { s }
}

pub fn file_size(bytes: f64) -> String {
    let mut v = bytes;
    for unit in ["B", "KB", "MB"] {
        if v < 1024.0 {
            return if unit == "B" { format!("{v} B") } else { format!("{v:.1} {unit}") };
        }
        v /= 1024.0;
    }
    format!("{v:.1} GB")
}

pub fn file_kind(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "svg" | "bmp" | "avif" => "image",
        "mp4" | "webm" | "ogg" | "mov" | "m4v" => "video",
        "mp3" | "wav" | "m4a" | "flac" | "aac" => "audio",
        "txt" | "md" | "log" | "csv" | "json" | "xml" | "html" | "css" | "js" | "srt" | "yml" | "yaml" => "text",
        "pdf" => "pdf",
        _ => "other",
    }
}

/// To sort by date: rows without one go last.
pub fn date_key(s: &str) -> NaiveDate {
    parse_date(s).unwrap_or(NaiveDate::MAX)
}
