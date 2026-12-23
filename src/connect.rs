//! Connects Order Studio to the Claude desktop app: adds the MCP server to its configuration.
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::fail::Res;
use crate::paths::Paths;

const FILE: &str = "claude_desktop_config.json";
const NAME: &str = "order-studio";

pub struct Status {
    pub connected: bool,
    pub up_to_date: bool,
    pub snippet: Value,
    pub file: PathBuf,
}

/// The configuration files of every Claude app installed here: the usual one, the one of the Microsoft Store,
/// and `Claude-Data` folders. The usual one comes first, even when it does not exist yet.
fn configs() -> Vec<PathBuf> {
    let roaming = dirs::config_dir().unwrap_or_default();
    let mut out = vec![roaming.join("Claude").join(FILE)];
    if let Some(local) = dirs::data_local_dir() {
        for entry in std::fs::read_dir(local.join("Packages")).into_iter().flatten().flatten() {
            if entry.file_name().to_string_lossy().starts_with("Claude_") {
                let dir = entry.path().join("LocalCache").join("Roaming").join("Claude");
                if dir.is_dir() { out.push(dir.join(FILE)); }
            }
        }
        for root in [&local, &roaming] {
            find_data(root, 0, &mut out);
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|f| seen.insert(f.clone()));
    out
}
fn find_data(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    if depth > 4 { return; }
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if !entry.file_type().is_ok_and(|t| t.is_dir()) { continue; }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.eq_ignore_ascii_case("Claude-Data") {
            out.push(entry.path().join(FILE));
        } else if depth == 0 && !name.to_lowercase().contains("claude") {
            // only folders of Claude are worth a look inside
        } else {
            find_data(&entry.path(), depth + 1, out);
        }
    }
}

fn entry(paths: &Paths) -> Value {
    json!({ "command": std::env::current_exe().unwrap_or_default(), "args": ["mcp"], "env": { "ORDER_STUDIO_DATA": paths.data } })
}
/// None when the file does not exist; an error when it is not valid JSON, so that it is never overwritten.
fn read(file: &Path) -> Res<Option<Value>> {
    let Ok(text) = std::fs::read_to_string(file) else { return Ok(None) };
    let text = text.trim_start_matches('\u{feff}').trim();
    if text.is_empty() { return Ok(Some(json!({}))); }
    match serde_json::from_str::<Value>(text) {
        Ok(v) if v.is_object() => Ok(Some(v)),
        _ => Err(format!("{} is not valid JSON. Fix it, then try again.", file.display()).into()),
    }
}
fn save(file: &Path, config: &Value) -> Res<()> {
    if let Some(dir) = file.parent() { std::fs::create_dir_all(dir)?; }
    if file.exists() { std::fs::copy(file, file.with_extension("json.bak"))?; }
    Ok(crate::paths::write_atomic(file, format!("{config:#}").as_bytes())?)
}

pub fn status(paths: &Paths) -> Status {
    let (files, wanted) = (configs(), entry(paths));
    let found = files.iter().find_map(|f| read(f).ok().flatten().filter(|c| c["mcpServers"][NAME].is_object()).map(|c| (f, c)));
    Status {
        connected: found.is_some(),
        up_to_date: found.as_ref().is_some_and(|(_, c)| c["mcpServers"][NAME] == wanted),
        file: found.as_ref().map_or_else(|| files[0].clone(), |(f, _)| (*f).clone()),
        snippet: json!({ "mcpServers": { NAME: wanted } }),
    }
}

pub fn connect(paths: &Paths) -> Res<()> {
    let files = configs();
    let mut known: Vec<(PathBuf, Value)> = vec![];
    for f in &files {
        // a Claude that is installed but was never configured has a folder and no file
        if f.parent().is_some_and(Path::is_dir) { known.push((f.clone(), read(f)?.unwrap_or_else(|| json!({})))); }
    }
    if known.is_empty() { known.push((files[0].clone(), json!({}))); }
    for (file, mut config) in known {
        if !config["mcpServers"].is_object() { config["mcpServers"] = json!({}); }
        config["mcpServers"][NAME] = entry(paths);
        save(&file, &config)?;
    }
    Ok(())
}

pub fn disconnect() -> Res<()> {
    for file in configs() {
        if let Some(mut config) = read(&file)? && let Some(servers) = config["mcpServers"].as_object_mut() && servers.shift_remove(NAME).is_some() {
            save(&file, &config)?;
        }
    }
    Ok(())
}
