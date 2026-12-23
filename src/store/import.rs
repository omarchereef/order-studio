//! Import an old Ordio (or Order Studio web version) installation: its database and its uploaded files.
use std::path::{Path, PathBuf};

use crate::db::Db;
use crate::fail::{Fail, Res};
use crate::paths::Paths;
use crate::value::now_ms;

fn with(file: &Path, ext: &str) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(ext);
    name.into()
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<usize> {
    std::fs::create_dir_all(to)?;
    let mut n = 0;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            n += copy_dir(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), target)?;
            n += 1;
        }
    }
    Ok(n)
}

/// Replace the open database by the one found in `src`; the current one is kept next to it as a backup.
/// Returns (projects, files).
pub fn run(db: &mut Db, paths: &Paths, src: &str) -> Res<(i64, usize)> {
    let src = src.trim().trim_matches('"');
    if src.is_empty() {
        return Err("No folder path given".into());
    }
    let base = Path::new(src);
    let names = ["", "ordio.db", "database/ordio.db", "server/database/ordio.db", "order-studio.db", "data/order-studio.db", "server/data/order-studio.db"];
    let is_db = |f: &PathBuf| f.extension().is_some_and(|e| e == "db") && f.is_file();
    let found = names.iter().map(|n| if n.is_empty() { base.to_owned() } else { base.join(n) }).find(is_db);
    let found = found.ok_or("No ordio.db / order-studio.db found in that folder")?;
    let current = db.file().to_owned();
    if found.canonicalize()? == current.canonicalize()? {
        return Err("That is the database already in use".into());
    }
    // check it before touching anything
    let check = rusqlite::Connection::open_with_flags(&found, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).and_then(|c| c.query_row("SELECT COUNT(*) FROM projects", [], |r| r.get::<_, i64>(0)));
    check.map_err(|e| Fail(format!("This database cannot be read: {e}")))?;

    db.close();
    let stamp = now_ms();
    let swap = || -> std::io::Result<()> {
        for ext in ["", "-wal", "-shm"] {
            let f = with(&current, ext);
            if f.exists() {
                std::fs::rename(&f, with(&current, &format!(".backup-{stamp}{ext}")))?;
            }
        }
        for ext in ["", "-wal"] {
            if with(&found, ext).exists() {
                std::fs::copy(with(&found, ext), with(&current, ext))?;
            }
        }
        Ok(())
    };
    let swapped = swap();
    if swapped.is_err() && !current.exists() {
        // put the previous database back
        for ext in ["", "-wal", "-shm"] {
            let _ = std::fs::rename(with(&current, &format!(".backup-{stamp}{ext}")), with(&current, ext));
        }
    }
    *db = Db::open(paths, &current)?;
    swapped?;

    let dir = found.parent().unwrap_or(base);
    let mut files = 0;
    for uploads in [Some(dir.join("uploads")), dir.parent().map(|d| d.join("uploads"))].into_iter().flatten().filter(|d| d.is_dir()) {
        if uploads.canonicalize()? != paths.uploads().canonicalize().unwrap_or_default() {
            files += copy_dir(&uploads, &paths.uploads())?;
        }
    }
    Ok((db.count("SELECT COUNT(*) FROM projects", &[])?, files))
}
