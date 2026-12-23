//! Small helpers to work with JSON the way the interface expects it.
use serde_json::{Map, Number, Value};

pub type Row = Map<String, Value>;

/// Short ways to read a row.
pub trait Get {
    /// The value, or null
    fn v(&self, key: &str) -> &Value;
    /// Text ("" when empty)
    fn s(&self, key: &str) -> &str;
    fn n(&self, key: &str) -> f64;
    fn i(&self, key: &str) -> i64;
    fn b(&self, key: &str) -> bool;
    fn id(&self) -> i64 {
        self.i("id")
    }
    /// The id of a linked row, when there is one
    fn link(&self, key: &str) -> Option<i64> {
        Some(self.i(key)).filter(|i| *i != 0)
    }
}
impl Get for Row {
    fn v(&self, key: &str) -> &Value {
        self.get(key).unwrap_or(&Value::Null)
    }
    fn s(&self, key: &str) -> &str {
        self.v(key).as_str().unwrap_or("")
    }
    fn n(&self, key: &str) -> f64 {
        num(self.v(key))
    }
    fn i(&self, key: &str) -> i64 {
        num(self.v(key)) as i64
    }
    fn b(&self, key: &str) -> bool {
        truthy(self.v(key))
    }
}

/// `row!{ "title": x, "price": 10 }`
#[macro_export]
macro_rules! row {
    ($($t:tt)*) => { match ::serde_json::json!({ $($t)* }) { ::serde_json::Value::Object(m) => m, _ => unreachable!() } };
}

/// Empty, zero, false and null all count as "not set".
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// A number out of a number, a numeric string or a boolean; anything else is 0.
pub fn num(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::Bool(b) => f64::from(*b),
        Value::String(s) => s.trim().parse::<f64>().ok().filter(|n| n.is_finite()).unwrap_or(0.0),
        _ => 0.0,
    }
}

/// Whole numbers are written without a decimal part (1200, not 1200.0).
pub fn number(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 {
        return Value::from(n as i64);
    }
    Number::from_f64(n).map_or(Value::Null, Value::Number)
}

/// Round half up to `decimals` digits.
pub fn round(n: f64, decimals: i32) -> f64 {
    let f = 10f64.powi(decimals);
    (n * f + 0.5).floor() / f
}

pub fn percent(part: usize, total: usize) -> i64 {
    if total == 0 { 0 } else { round(part as f64 / total as f64 * 100.0, 0) as i64 }
}

/// Plain text of a string, number or boolean.
pub fn text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

/// `v` when it is set, otherwise `default`.
pub fn or(v: &Value, default: impl Into<Value>) -> Value {
    if truthy(v) { v.clone() } else { default.into() }
}

pub fn or_null(v: &Value) -> Value {
    or(v, Value::Null)
}

pub fn flag(v: &Value) -> Value {
    Value::from(i64::from(truthy(v)))
}

/// A JSON array, plain or stored as text; anything unreadable is an empty list.
pub fn parse_list(v: &Value) -> Vec<Value> {
    match v {
        Value::Array(a) => a.clone(),
        Value::String(s) => serde_json::from_str(s).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// `/a/b/photo.PNG` → `.PNG`; only plain letters and digits are kept, since the result names a file.
pub fn extension(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("");
    match base.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() && ext.len() <= 12 && ext.chars().all(|c| c.is_ascii_alphanumeric()) => format!(".{ext}"),
        _ => String::new(),
    }
}

pub fn today() -> String {
    chrono::Utc::now().format("%Y-%m-%d").to_string()
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(number(1200.0).to_string(), "1200");
        assert_eq!(number(12.5).to_string(), "12.5");
        assert_eq!(round(1.0005, 3), 1.001);
        assert_eq!(round(-2.5, 0), -2.0);
        assert_eq!(percent(1, 3), 33);
        assert_eq!(percent(0, 0), 0);
        assert_eq!(num(&Value::from(" 12.5 ")), 12.5);
        assert_eq!(num(&Value::from("abc")), 0.0);
    }

    #[test]
    fn extensions() {
        assert_eq!(extension("photo.PNG"), ".PNG");
        assert_eq!(extension("a.tar.gz"), ".gz");
        assert_eq!(extension(".gitignore"), "");
        assert_eq!(extension("x.p/../../ng"), "");
        assert_eq!(extension("x.a:b"), "");
    }
}
