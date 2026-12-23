//! The paper invoice: amounts, amounts in words, barcode, and the A4 sheet as HTML.
//! The same sheet is the preview on the screen and the pages of the PDF.
use std::fmt::Write;


use crate::store::invoices::totals;
use crate::value::{Get, Row, num, round, text as text_of};

/// The size of an A4 page, in CSS pixels
pub const PAGE: (f64, f64) = (794.0, 1123.0);

/// 1234.5 is "1 234,500" in French and "1,234.500" in English. The space is one that keeps the number whole,
/// at the end of a line and inside Arabic text.
pub fn amount(n: f64, decimals: i32, lang: &str) -> String {
    let decimals = decimals.clamp(0, 6);
    let text = format!("{:.*}", decimals as usize, round(n.abs(), decimals));
    let (whole, rest) = text.split_once('.').unwrap_or((&text, ""));
    let mut out = String::from(if n < 0.0 { "-" } else { "" });
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) { out.push(if lang == "fr" { '\u{a0}' } else { ',' }) }
        out.push(c);
    }
    if decimals > 0 {
        out.push(if lang == "fr" { ',' } else { '.' });
        out.push_str(rest);
    }
    out
}

/// 2026-12-23 is written 23-12-2026.
fn day(d: &str) -> String {
    let mut p = d.get(..10).unwrap_or(d).split('-');
    match (p.next(), p.next(), p.next()) {
        (Some(y), Some(m), Some(d)) => format!("{d}-{m}-{y}"),
        _ => d.to_owned(),
    }
}

/* ── Amounts in words ───────────────────────────────── */

const FR: [&str; 17] = ["zéro", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze", "treize", "quatorze", "quinze", "seize"];
const FR_TENS: [&str; 7] = ["", "", "vingt", "trente", "quarante", "cinquante", "soixante"];

fn french_100(n: usize) -> String {
    let (t, u) = (n / 10, n % 10);
    match (t, u) {
        _ if n <= 16 => FR[n].into(),
        (1, _) => format!("dix-{}", FR[u]),
        (7, 1) => "soixante et onze".into(),
        (7, _) => format!("soixante-{}", french_100(10 + u)),
        (8, 0) => "quatre-vingts".into(),
        (8 | 9, _) => format!("quatre-vingt-{}", french_100(n - 80)),
        (_, 0) => FR_TENS[t].into(),
        (_, 1) => format!("{} et un", FR_TENS[t]),
        _ => format!("{}-{}", FR_TENS[t], FR[u]),
    }
}
/// `last`: nothing follows, so "cent" and "quatre-vingt" can take an s
fn french_1000(n: usize, last: bool) -> String {
    let (h, r) = (n / 100, n % 100);
    let hundreds = match h { 0 => String::new(), 1 => "cent".into(), _ => format!("{} cent{}", FR[h], if r == 0 && last { "s" } else { "" }) };
    let rest = match r { 0 => String::new(), 80 if !last => "quatre-vingt".into(), _ => french_100(r) };
    [hundreds, rest].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ")
}

const EN: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
const EN_TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

fn english_1000(n: usize) -> String {
    let (h, r) = (n / 100, n % 100);
    let mut out = vec![];
    if h > 0 { out.push(format!("{} hundred", EN[h])) }
    match r { 0 => {} 1..20 => out.push(EN[r].into()), _ if r % 10 == 0 => out.push(EN_TENS[r / 10].into()), _ => out.push(format!("{}-{}", EN_TENS[r / 10], EN[r % 10])) }
    out.join(" and ")
}

pub fn words(n: u64, lang: &str) -> String {
    let french = lang != "en";
    if n == 0 { return if french { FR[0] } else { EN[0] }.into(); }
    let mut parts = vec![];
    let mut rest = n;
    for (size, fr, en) in [(1_000_000_000, "milliard", "billion"), (1_000_000, "million", "million"), (1000, "mille", "thousand")] {
        let q = rest / size;
        rest %= size;
        if q == 0 { continue; }
        // a billion of billions is not an invoice: only the size of the number matters here
        let q = (q % 1000) as usize;
        parts.push(match (french, fr) {
            (false, _) => format!("{} {en}", english_1000(q)),
            (_, "mille") if q == 1 => "mille".into(),
            (_, "mille") => format!("{} mille", french_1000(q, false)),
            _ => format!("{} {fr}{}", french_1000(q, true), if q > 1 { "s" } else { "" }),
        });
    }
    if rest > 0 { parts.push(if french { french_1000(rest as usize, true) } else { english_1000(rest as usize) }) }
    parts.join(" ")
}

/// One, many, a part, many parts, and how many parts make one
fn currency_words(currency: &str, french: bool) -> Option<[&'static str; 4]> {
    Some(match (currency.to_uppercase().as_str(), french) {
        ("DT" | "TND", _) => ["dinar", "dinars", "millime", "millimes"],
        ("EUR" | "€", true) => ["euro", "euros", "centime", "centimes"],
        ("EUR" | "€", false) => ["euro", "euros", "cent", "cents"],
        ("USD" | "$", _) => ["dollar", "dollars", "cent", "cents"],
        ("SAR", _) => ["riyal", "riyals", "halala", "halalas"],
        ("QAR", _) => ["riyal", "riyals", "dirham", "dirhams"],
        ("AED", _) => ["dirham", "dirhams", "fils", "fils"],
        _ => return None,
    })
}
pub fn amount_in_words(n: f64, currency: &str, lang: &str) -> String {
    let names = currency_words(currency, lang != "en");
    let parts = if names.is_some_and(|w| w[0] == "dinar") { 1000.0 } else { 100.0 };
    let n = n.abs();
    let (mut whole, mut part) = (n.floor() as u64, ((n - n.floor()) * parts).round() as u64);
    if part as f64 >= parts { whole += 1; part = 0; }
    let name = names.map_or(currency, |w| w[usize::from(whole > 1)]);
    let main = format!("{} {name}", words(whole, lang));
    if part == 0 { return main; }
    let and = if lang == "en" { "and" } else { "et" };
    format!("{main} {and} {} {}", words(part, lang), names.map_or("", |w| w[2 + usize::from(part > 1)])).trim_end().to_owned()
}

/* ── Barcode (Code 128, set B) ──────────────────────── */

const C128: &str = "212222 222122 222221 121223 121322 131222 122213 122312 132212 221213 221312 231212 112232 122132 122231 113222 123122 123221 223211 221132 221231 213212 223112 312131 311222 321122 321221 312212 322112 322211 212123 212321 232121 111323 131123 131321 112313 132113 132311 211313 231113 231311 112133 112331 132131 113123 113321 133121 313121 211331 231131 213113 213311 213131 311123 311321 331121 312113 312311 332111 314111 221411 431111 111224 111422 121124 121421 141122 141221 112214 112412 122114 122411 142112 142211 241211 221114 413111 241112 134111 111242 121142 121241 114212 124112 124211 411212 421112 421211 212141 214121 412121 111143 111341 131141 114113 114311 411113 411311 113141 114131 311141 411131 211412 211214 211232 2331112";

/// The black bars (place, width) and the width of the whole, with the white around it.
pub fn barcode(text: &str) -> (Vec<(u32, u32)>, u32) {
    let shapes: Vec<&str> = C128.split(' ').collect();
    let mut codes = vec![104];
    codes.extend(text.chars().map(|c| (c as usize).checked_sub(32).filter(|c| *c < 95).unwrap_or(0)));
    let sum: usize = 104 + codes.iter().enumerate().skip(1).map(|(i, c)| i * c).sum::<usize>();
    codes.extend([sum % 103, 106]);
    let (mut bars, mut x) = (vec![], 10);
    for code in codes {
        for (i, w) in shapes[code].bytes().map(|b| u32::from(b - b'0')).enumerate() {
            if i % 2 == 0 { bars.push((x, w)) }
            x += w;
        }
    }
    (bars, x + 10)
}

/* ── The sheet ──────────────────────────────────────── */

struct Words {
    title: &'static str, no: &'static str, client: &'static str, date: &'static str, due: &'static str, tax_id: &'static str, columns: [&'static str; 7],
    subtotal: &'static str, base: &'static str, tax: &'static str, total: &'static str, sum: &'static str, contact: &'static str, bank: &'static str, bank_name: &'static str, tax_code: &'static str,
}
const FRENCH: Words = Words {
    title: "FACTURE", no: "N°", client: "CLIENT", date: "Date", due: "Échéance", tax_id: "M/F", columns: ["Référence", "Description", "Quantité", "Unité", "PU HT", "TVA", "Total HT"],
    subtotal: "TOTAL HT", base: "BASE TVA", tax: "TOTAL TVA", total: "NET À PAYER", sum: "Arrêtée la présente facture à la somme de :", contact: "INFORMATIONS DE CONTACT", bank: "INFORMATIONS BANCAIRES", bank_name: "Banque", tax_code: "Code TVA",
};
const ENGLISH: Words = Words {
    title: "INVOICE", no: "No.", client: "BILL TO", date: "Date", due: "Due", tax_id: "Tax ID", columns: ["Reference", "Description", "Qty", "Unit", "Unit price", "VAT", "Total"],
    subtotal: "SUBTOTAL", base: "VAT BASE", tax: "TOTAL VAT", total: "TOTAL DUE", sum: "This invoice is set at the sum of:", contact: "CONTACT", bank: "BANK DETAILS", bank_name: "Bank", tax_code: "Tax code",
};

fn safe(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
/// A line of text, when there is something to say
fn line(label: &str, text: &str) -> String {
    if text.is_empty() { String::new() } else { format!("<div>{label}{}</div>", safe(text)) }
}

/// Where the parts of a long invoice are moved down, so that no line is cut between two pages.
#[derive(Clone, Default)]
pub struct Pages {
    pub count: usize,
    /// (part, space added before it)
    pub gaps: Vec<(usize, f64)>,
}

/// `seller`: the invoice settings. `asset`: the address of a picture of the data folder.
pub fn sheet(inv: &Row, seller: &Row, client: &Row, pages: &Pages, asset: &dyn Fn(&str) -> String) -> String {
    let lang = if inv.s("language") == "en" { "en" } else { "fr" };
    let w = if lang == "en" { ENGLISH } else { FRENCH };
    let decimals = if inv.v("decimals").is_null() { 3 } else { inv.i("decimals") as i32 };
    let currency = [inv.s("currency"), seller.s("currency"), "DT"].into_iter().find(|c| !c.is_empty()).unwrap_or_default();
    let money = |n: f64| format!("{} {}", amount(n, decimals, lang), safe(currency));
    let items = inv.v("items").as_array().cloned().unwrap_or_default();
    let sums = totals(&items, decimals);
    let accent = Some(seller.s("accent")).filter(|a| a.len() == 7 && a.starts_with('#') && a[1..].bytes().all(|b| b.is_ascii_hexdigit())).unwrap_or("#111111");
    let count = pages.count.max(1);
    let mut part = 0;
    // every part of the sheet that must stay whole
    // (`again` is repeated above it when it starts a page)
    let mut open_after = |again: &str, style: &str| {
        let gap = pages.gaps.iter().find(|g| g.0 == part).map(|g| g.1);
        part += 1;
        format!("<div class=\"part\" style=\"padding-top:{}px\">{}<div style=\"{style}\">", gap.unwrap_or(0.0), if gap.is_some() { again } else { "" })
    };
    let mut open = |style: &str| open_after("", style);
    let mut h = String::new();
    let sized = |file: &str, style: &str| format!("<img src=\"{}\" style=\"object-fit:contain;{style}\">", safe(&asset(file)));

    let _ = write!(h, "<div style=\"position:relative;width:794px;min-height:{}px;background:#fff;color:#111;font-family:Inter,'Noto Kufi Arabic',Arial,sans-serif;font-size:11px;line-height:1.5;letter-spacing:0;padding:40px 46px 150px;direction:ltr;text-align:left\">", PAGE.1 * count as f64);

    // Logo, title, number
    h.push_str(&open("display:flex;align-items:flex-start;justify-content:space-between"));
    h.push_str("<div style=\"min-height:60px\">");
    if seller.b("logo_url") { h.push_str(&sized(seller.s("logo_url"), "max-height:70px;max-width:220px;object-position:left top")) }
    let number = safe(inv.s("number"));
    let (bars, width) = barcode(if inv.b("number") { inv.s("number") } else { " " });
    let scale = (f64::from(width) * 1.1).min(220.0) / f64::from(width);
    let bars: String = bars.iter().map(|(x, w)| format!("M{:.2} 0h{:.2}v30H{:.2}z", f64::from(*x) * scale, f64::from(*w) * scale, f64::from(*x) * scale)).collect();
    let width = f64::from(width) * scale;
    let _ = write!(h, "</div><div style=\"text-align:right\"><div style=\"font-size:30px;font-weight:800;letter-spacing:-.3px;line-height:1;color:{accent}\">{}</div><div style=\"font-size:13px;margin-top:8px\">{} <b>{number}</b></div>", w.title, w.no);
    let _ = write!(h, "<div style=\"display:flex;flex-direction:column;align-items:flex-end;margin-top:8px\"><svg width=\"{width:.1}\" height=\"30\" viewBox=\"0 0 {width:.1} 30\"><path d=\"{bars}\" fill=\"#111111\"></path></svg><div style=\"width:{width:.1}px;text-align:center;font-size:9px;line-height:12px;letter-spacing:.8px\">{number}</div></div></div></div></div>");

    // Client and date
    let frame = format!("border:1px solid #e5e5e5;border-top:3px solid {accent}");
    h.push_str(&open("display:flex;justify-content:space-between;align-items:flex-start;margin-top:22px"));
    let (company, person) = (client.s("company_name"), client.s("full_name"));
    let _ = write!(h, "<div style=\"{frame};width:300px;padding:12px 14px 14px\"><div style=\"font-size:14px;font-weight:500;margin-bottom:6px\">{}</div><div style=\"font-size:12px\">{}</div>", w.client, safe(if company.is_empty() { person } else { company }));
    if !company.is_empty() && company != person { let _ = write!(h, "<div style=\"font-size:10.5px;color:#444\">{}</div>", safe(person)); }
    if client.b("address") { let _ = write!(h, "<div style=\"font-size:10.5px;line-height:1.6;white-space:pre-line;margin-top:2px\">{}</div>", safe(client.s("address"))); }
    let _ = write!(h, "<div style=\"margin-top:10px;padding-left:6px;font-size:10.5px;line-height:1.7\">{}{}</div></div>", line(&format!("{} ", w.tax_id), client.s("tax_id")), line("Mobile : ", client.s("phone")));
    let _ = write!(h, "<div style=\"{frame};width:170px;padding:12px\"><div>{} {}</div>", w.date, safe(&day(inv.s("date"))));
    if inv.b("due_date") { let _ = write!(h, "<div style=\"margin-top:4px\">{} {}</div>", w.due, safe(&day(inv.s("due_date")))); }
    h.push_str("</div></div></div>");

    // Lines
    let prices: Vec<(String, String)> = items.iter().map(|it| (money(num(&it["price"])), money(num(&it["qty"]) * num(&it["price"])))).collect();
    let wide = |least: usize, texts: &dyn Fn(&(String, String)) -> usize| prices.iter().map(|p| texts(p) * 6 + 18).max().unwrap_or(0).max(least);
    let widths = [22, 74, 0, 62, 46, wide(78, &|p| p.0.chars().count()), 46, wide(82, &|p| p.1.chars().count())];
    let cell = |i: usize, text: &str| {
        let size = if i == 2 { "flex:1;min-width:0".to_owned() } else { format!("width:{}px;flex-shrink:0{}", widths[i], if i >= 5 { ";white-space:nowrap" } else { "" }) };
        format!("<div style=\"{size};padding:0 {};text-align:{}\">{text}</div>", if i == 0 { "0" } else { "8px" }, match i { 1 | 2 => "left", 5.. => "right", _ => "center" })
    };
    let names: String = std::iter::once("#").chain(w.columns).enumerate().map(|(i, c)| cell(i, c)).collect();
    let names = format!("<div style=\"display:flex;font-size:10.5px;border:1px solid #e5e5e5;border-bottom:0;background:#e3e3e3;font-weight:700;padding:9px 0\">{names}</div>");
    let _ = write!(h, "{}{names}</div></div>", open("margin-top:34px"));
    for (i, it) in items.iter().enumerate() {
        h.push_str(&open_after(&names, &format!("display:flex;font-size:10.5px;padding:12px 0;border:1px solid #e5e5e5;border-bottom:0;border-top:{}", if i > 0 { "1px solid #eee" } else { "0" })));
        let text = |k: &str| safe(&text_of(&it[k]));
        let mut about = format!("<div style=\"white-space:pre-line\">{}</div>", text("description"));
        if !text("details").is_empty() { let _ = write!(about, "<div style=\"margin-top:10px;white-space:pre-line;color:#222\">{}</div>", text("details")); }
        let cells = [(i + 1).to_string(), text("ref"), about, text("qty"), text("unit"), prices[i].0.clone(), format!("{} %", num(&it["tva"])), prices[i].1.clone()];
        for (i, c) in cells.iter().enumerate() { h.push_str(&cell(i, c)) }
        h.push_str("</div></div>");
    }
    h.push_str("<div style=\"height:20px;border:1px solid #e5e5e5;border-top:0\"></div>");

    // Totals
    let mut open = |style: &str| open_after("", style);
    h.push_str(&open("display:flex;flex-direction:column;align-items:flex-end;padding-top:12px"));
    let _ = write!(h, "<div style=\"{frame};width:240px\">");
    for (i, (k, v)) in [(w.subtotal, sums.ht), (w.base, sums.base), (w.tax, sums.tva)].into_iter().enumerate() {
        let _ = write!(h, "<div style=\"display:flex;justify-content:space-between;padding:9px 8px{}\"><span>{k}</span><span>{}</span></div>", if i > 0 { ";border-top:1px solid #e5e5e5" } else { "" }, money(v));
    }
    let _ = write!(h, "</div><div style=\"margin-top:26px;min-width:240px;background:#e3e3e3;border-top:2px solid {accent};padding:11px 16px;display:flex;justify-content:space-between;gap:14px;font-size:13px;font-weight:800;white-space:nowrap\"><span>{}</span><span>{}</span></div></div></div>", w.total, money(sums.ttc));

    h.push_str(&open("margin-top:6px;line-height:1.6"));
    let _ = write!(h, "<div>{}</div><div>{}</div></div></div>", w.sum, safe(&amount_in_words(sums.ttc, currency, lang)));
    if inv.b("notes") {
        h.push_str(&open("margin-top:14px;font-size:10.5px;color:#333;white-space:pre-line"));
        let _ = write!(h, "{}</div></div>", safe(inv.s("notes")));
    }

    // Stamp and signature
    let (stamp, signature) = (inv.b("stamp") && seller.b("stamp_url"), inv.b("signature") && seller.b("signature_url"));
    if stamp || signature {
        h.push_str(&open("position:relative;width:240px;height:150px;margin-top:24px;margin-left:70px"));
        let turn = if seller.v("stamp_rotate").is_null() { -3.0 } else { seller.n("stamp_rotate") };
        if stamp { h.push_str(&sized(seller.s("stamp_url"), &format!("position:absolute;left:0;top:0;width:190px;height:120px;transform:rotate({turn}deg);mix-blend-mode:multiply;opacity:.92"))) }
        if signature { h.push_str(&sized(seller.s("signature_url"), "position:absolute;left:90px;top:50px;width:140px;height:90px;mix-blend-mode:multiply")) }
        h.push_str("</div></div>");
    }

    // Foot of the last page
    let column = |title: &str, lines: [String; 4]| format!("<div style=\"flex:1;min-width:0\"><div>{title}</div>{}</div>", lines.concat());
    let s = |k: &str| seller.s(k);
    let _ = write!(h, "<div style=\"position:absolute;left:0;right:0;bottom:0;padding:0 46px 18px\"><div style=\"border-top:1.5px solid {accent};margin:0 -46px 14px\"></div><div style=\"display:flex;gap:18px;font-size:9.5px;line-height:1.75\">{}{}{}</div>",
        column(&safe(&s("name").to_uppercase()), [line("", s("address")), line("", s("city")), line(&format!("{} : ", w.tax_code), s("tax_code")), String::new()]),
        column(w.contact, [line("@ ", s("email")), line("☏ ", s("phone")), line("", s("website")), String::new()]),
        column(w.bank, [line(&format!("{} ", w.bank_name), s("bank")), line("IBAN ", s("iban")), line("SWIFT ", s("swift")), String::new()]));
    if seller.b("footer_note") { let _ = write!(h, "<div style=\"text-align:center;font-size:9px;color:#555;margin-top:6px\">{}</div>", safe(s("footer_note"))); }
    let _ = write!(h, "<div style=\"text-align:center;font-size:9.5px;margin-top:8px\">Page {count} / {count}</div></div></div>");
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts() {
        assert_eq!(amount(1234567.5, 3, "fr"), "1\u{a0}234\u{a0}567,500");
        assert_eq!(amount(-1234.5, 2, "en"), "-1,234.50");
        assert_eq!(amount(750.0, 0, "fr"), "750");
        assert_eq!(day("2026-12-23 10:00:00"), "23-12-2026");
    }
    #[test]
    fn french_numbers() {
        let w = |n| words(n, "fr");
        for (n, text) in [(0, "zéro"), (17, "dix-sept"), (21, "vingt et un"), (71, "soixante et onze"), (77, "soixante-dix-sept"), (80, "quatre-vingts"), (81, "quatre-vingt-un"), (91, "quatre-vingt-onze"),
            (99, "quatre-vingt-dix-neuf"), (200, "deux cents"), (201, "deux cent un"), (1000, "mille"), (80_000, "quatre-vingt mille"), (200_000, "deux cent mille"), (2_000_000, "deux millions"), (1_234_567, "un million deux cent trente-quatre mille cinq cent soixante-sept")] {
            assert_eq!(w(n), text);
        }
    }
    #[test]
    fn amounts_in_words() {
        assert_eq!(amount_in_words(750.0, "DT", "fr"), "sept cent cinquante dinars");
        assert_eq!(amount_in_words(1.5, "TND", "fr"), "un dinar et cinq cents millimes");
        assert_eq!(amount_in_words(1121.01, "usd", "en"), "one thousand one hundred and twenty-one dollars and one cent");
        assert_eq!(amount_in_words(2.999, "€", "fr"), "trois euros");
        assert_eq!(amount_in_words(5.0, "MAD", "fr"), "cinq MAD");
    }
    #[test]
    fn barcodes() {
        // start B, "A", sum (104 + 33) % 103 = 34, stop
        let (bars, width) = barcode("A");
        assert_eq!(width, 10 + 11 * 3 + 13 + 10);
        assert_eq!(bars[..3], [(10, 2), (13, 1), (16, 1)]);
        assert_eq!(bars.len(), 3 * 3 + 4);
    }
}
