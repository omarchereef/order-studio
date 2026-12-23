//! Where Order Studio keeps its data: `%APPDATA%\Order Studio\data` — the same folder the Electron versions used,
//! so an update finds everything in place. `ORDER_STUDIO_DATA` overrides it.
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Paths {
    pub data: PathBuf,
}

impl Paths {
    pub fn new(data: PathBuf) -> Self {
        Self { data }
    }

    pub fn from_env() -> Self {
        Self::new(std::env::var_os("ORDER_STUDIO_DATA").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| Self::app_dir().join("data")))
    }

    /// `%APPDATA%\Order Studio`
    pub fn app_dir() -> PathBuf {
        dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("Order Studio")
    }

    pub fn create(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(self.project_files())
    }

    pub fn uploads(&self) -> PathBuf {
        self.data.join("uploads")
    }
    pub fn project_files(&self) -> PathBuf {
        self.uploads().join("project-files")
    }
    pub fn main_db(&self) -> PathBuf {
        self.data.join("order-studio.db")
    }
    pub fn runtime(&self) -> PathBuf {
        self.data.join("runtime.json")
    }

    /// `/uploads/project-files/x.png` → the file inside the uploads folder (never outside it).
    pub fn upload_path(&self, url: &str) -> Option<PathBuf> {
        let rel = url.trim_start_matches('/');
        let rel = rel.strip_prefix("uploads").unwrap_or(rel).trim_start_matches('/');
        let rel = Path::new(rel);
        let inside = !rel.as_os_str().is_empty() && rel.components().all(|c| matches!(c, Component::Normal(_)));
        inside.then(|| self.uploads().join(rel))
    }
}

/// Write a file through a temporary one, so a crash never leaves half a file.
pub fn write_atomic(file: &Path, content: &[u8]) -> std::io::Result<()> {
    let tmp = file.with_extension("tmp");
    std::fs::write(&tmp, content)?;
    std::fs::rename(&tmp, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_path_stays_inside() {
        let p = Paths::new("/data".into());
        assert_eq!(p.upload_path("/uploads/project-files/a.png"), Some("/data/uploads/project-files/a.png".into()));
        assert_eq!(p.upload_path("/uploads/a.png"), Some("/data/uploads/a.png".into()));
        for bad in ["/uploads/../order-studio.db", "/uploads/a/../../x", "", "/uploads/"] {
            assert_eq!(p.upload_path(bad), None, "{bad}");
        }
    }
}
