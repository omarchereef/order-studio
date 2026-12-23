//! Pictures and project files kept in the data folder.
use std::path::Path;

use super::one;
use crate::args;
use crate::db::Db;
use crate::fail::{Fail, Res};
use crate::paths::Paths;
use crate::value::{now_ms, Get, Row};

pub const IMAGES: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "avif", "bmp", "svg"];
const MB: u64 = 1024 * 1024;

pub fn extension(file: &Path) -> String {
    file.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn unique() -> Res<String> {
    let mut r = [0u8; 4];
    getrandom::fill(&mut r).map_err(|e| Fail(e.to_string()))?;
    Ok(format!("{}-{}", now_ms(), u32::from_le_bytes(r) % 1_000_000_000))
}

/// Copy a picture into the data folder; `kind` is client, project or asset. Returns its `/uploads/…` address.
pub fn add_image(paths: &Paths, src: &Path, kind: &str) -> Res<String> {
    let meta = std::fs::metadata(src).ok().filter(|m| m.is_file()).ok_or_else(|| Fail(format!("File not found: {}", src.display())))?;
    let ext = extension(src);
    if !IMAGES.contains(&ext.as_str()) {
        return Err("Not an image file".into());
    }
    if meta.len() > 20 * MB {
        return Err("Image is larger than 20MB".into());
    }
    let name = format!("{kind}-{}.{ext}", unique()?);
    std::fs::create_dir_all(paths.uploads())?;
    std::fs::copy(src, paths.uploads().join(&name))?;
    Ok(format!("/uploads/{name}"))
}

fn mime(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "avif" => "image/avif",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "m4a" => "audio/mp4",
        "pdf" => "application/pdf",
        "txt" | "log" => "text/plain",
        "md" => "text/markdown",
        "csv" => "text/csv",
        "html" => "text/html",
        "css" => "text/css",
        "js" => "text/javascript",
        "json" => "application/json",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    }
}

pub fn of_project(db: &Db, project: i64) -> Res<Vec<Row>> {
    Ok(db.all("SELECT * FROM project_files WHERE project_id = ? ORDER BY created_at DESC, id DESC", args![project])?)
}

fn save(db: &Db, project: i64, name: &str, ext: &str, size: u64, stored: &str) -> Res<Row> {
    let id = db.run("INSERT INTO project_files (project_id, name, file_path, file_size, file_type) VALUES (?, ?, ?, ?, ?)", args![project, name, format!("/uploads/project-files/{stored}"), size, mime(ext)])?;
    one(db, "project_files", "File", id)
}

fn stored_name(ext: &str) -> Res<String> {
    Ok(if ext.is_empty() { unique()? } else { format!("{}.{ext}", unique()?) })
}

/// Copy a file into a project.
pub fn add(db: &Db, paths: &Paths, project: i64, src: &Path) -> Res<Row> {
    one(db, "projects", "Project", project)?;
    let meta = std::fs::metadata(src)?;
    if !meta.is_file() {
        return Err(Fail(format!("Not a file: {}", src.display())));
    }
    if meta.len() > 50 * MB {
        return Err("File is larger than 50MB".into());
    }
    let (name, ext) = (src.file_name().unwrap_or_default().to_string_lossy(), extension(src));
    let stored = stored_name(&ext)?;
    std::fs::create_dir_all(paths.project_files())?;
    std::fs::copy(src, paths.project_files().join(&stored))?;
    save(db, project, &name, &ext, meta.len(), &stored)
}

/// Create a text file in a project.
pub fn add_text(db: &Db, paths: &Paths, project: i64, name: &str, content: &str) -> Res<Row> {
    let ext = extension(Path::new(name));
    let stored = stored_name(&ext)?;
    std::fs::create_dir_all(paths.project_files())?;
    std::fs::write(paths.project_files().join(&stored), content)?;
    save(db, project, name, &ext, content.len() as u64, &stored)
}

pub fn write_text(db: &Db, paths: &Paths, id: i64, content: &str) -> Res<()> {
    let file = one(db, "project_files", "File", id)?;
    let path = paths.upload_path(file.s("file_path")).ok_or("File not found")?;
    std::fs::write(path, content)?;
    db.run("UPDATE project_files SET file_size = ? WHERE id = ?", args![content.len(), id])?;
    Ok(())
}

pub fn delete(db: &Db, paths: &Paths, id: i64) -> Res<()> {
    let file = one(db, "project_files", "File", id)?;
    db.run("DELETE FROM project_files WHERE id = ?", args![id])?;
    if let Some(p) = paths.upload_path(file.s("file_path")) {
        let _ = std::fs::remove_file(p);
    }
    Ok(())
}
