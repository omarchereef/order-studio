//! The data in use: the list of workspaces and the database of the active one.
use serde_json::Value;

use crate::db::Db;
use crate::fail::Res;
use crate::paths::Paths;
use crate::workspaces;

pub struct Session {
    pub paths: Paths,
    /// `workspaces.json`: `{active, list}`
    pub registry: Value,
    pub db: Db,
}

impl Session {
    pub fn open(paths: Paths) -> Res<Self> {
        paths.create()?;
        let registry = workspaces::read(&paths);
        let db = open(&paths, &registry)?;
        Ok(Self { paths, registry, db })
    }

    pub fn workspace(&self) -> &str {
        workspaces::active(&self.registry)
    }

    /// Read the list again, and follow the active workspace when it was changed by the app or by Claude.
    pub fn refresh(&mut self) -> Res<()> {
        self.registry = workspaces::read(&self.paths);
        if self.db.file() != workspaces::db_path(&self.paths, self.workspace()) {
            self.db = open(&self.paths, &self.registry)?;
        }
        Ok(())
    }

    pub fn switch(&mut self, id: &str) -> Res<()> {
        workspaces::set_active(&self.paths, id)?;
        self.refresh()
    }

    /// Change the data: everything `f` does is saved, or nothing when it fails.
    pub fn write<T>(&self, f: impl FnOnce(&Db) -> Res<T>) -> Res<T> {
        self.db.transaction(true, || f(&self.db))
    }
}

fn open(paths: &Paths, registry: &Value) -> Res<Db> {
    let file = workspaces::db_path(paths, workspaces::active(registry));
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    Ok(Db::open(paths, &file)?)
}
