//! Checks the arguments of a tool against its JSON schema (the parts of JSON Schema that `tools.json` uses).
use serde_json::{Map, Value};

use crate::value::Row;

/// The arguments with defaults filled in and unknown keys removed, or what is wrong with them.
pub fn check(schema: &Value, args: &Value) -> Result<Row, String> {
    let empty = Value::Object(Map::new());
    match visit(schema, if args.is_null() { &empty } else { args }, "")? {
        Value::Object(o) => Ok(o),
        _ => Err("an object is expected".into()),
    }
}

fn visit(schema: &Value, v: &Value, at: &str) -> Result<Value, String> {
    let wrong = |what: &str| Err(format!("{}{what}", if at.is_empty() { String::new() } else { format!("\"{at}\" ") }));
    let ok = match schema["type"].as_str() {
        Some("string") => v.is_string(),
        Some("number") => v.is_number(),
        Some("integer") => v.as_f64().is_some_and(|n| n.fract() == 0.0),
        Some("boolean") => v.is_boolean(),
        Some("array") => v.is_array(),
        Some("object") => v.is_object(),
        _ => true,
    };
    if !ok {
        return wrong(&format!("must be of type {}", schema["type"].as_str().unwrap_or("")));
    }
    if let Some(options) = schema["enum"].as_array().filter(|o| !o.contains(v)) {
        let options: Vec<&str> = options.iter().filter_map(Value::as_str).collect();
        return wrong(&format!("must be one of: {}", options.join(", ")));
    }
    let n = v.as_f64().unwrap_or(0.0);
    if schema["minimum"].as_f64().is_some_and(|m| n < m) || schema["maximum"].as_f64().is_some_and(|m| n > m) {
        return wrong("is out of range");
    }
    match v {
        // 3.0 is an integer too
        Value::Number(_) if schema["type"] == "integer" => Ok(Value::from(n as i64)),
        Value::Array(list) => list.iter().enumerate().map(|(i, x)| visit(&schema["items"], x, &format!("{at}[{i}]"))).collect(),
        Value::Object(o) => {
            let Some(properties) = schema["properties"].as_object() else { return Ok(v.clone()) };
            let mut out = Map::new();
            for (key, sub) in properties {
                let path = if at.is_empty() { key.clone() } else { format!("{at}.{key}") };
                let required = schema["required"].as_array().is_some_and(|r| r.contains(&Value::from(key.as_str())));
                match (o.get(key), sub.get("default")) {
                    (Some(x), _) if !x.is_null() || required => { out.insert(key.clone(), visit(sub, x, &path)?); }
                    (_, Some(default)) => { out.insert(key.clone(), default.clone()); }
                    _ if required => return Err(format!("\"{path}\" is required")),
                    _ => {}
                }
            }
            Ok(out.into())
        }
        _ => Ok(v.clone()),
    }
}
