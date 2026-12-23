//! SQLite: one database file per workspace. Rows are plain JSON objects.
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::types::{Value as Sql, ValueRef};
use rusqlite::{Connection, TransactionBehavior};
use serde_json::Value;

use crate::paths::Paths;
use crate::value::{number, Row};

const SCHEMA: &str = include_str!("schema.sql");
const BACKUPS: usize = 7;

/// Columns added after the first versions (also covers databases coming from Ordio).
const MIGRATIONS: &[(&str, &str, &str)] = &[
    ("clients", "tiktok", "TEXT"),
    ("clients", "youtube", "TEXT"),
    ("projects", "notes", "TEXT"),
    ("projects", "priority", "TEXT DEFAULT 'Medium'"),
    ("clients", "avatar_icon", "TEXT"),
    ("clients", "tax_id", "TEXT"),
    ("board_cards", "task_id", "INTEGER"),
    ("board_lists", "is_done", "INTEGER DEFAULT 0"),
    ("boards", "use_cover", "INTEGER DEFAULT 1"),
    ("projects", "folder_path", "TEXT"),
];

#[derive(Debug)]
pub enum Error {
    Sql(rusqlite::Error),
    /// A list or an object was given where a single value is expected
    NotAValue,
    Closed,
}
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::Sql(e)
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sql(rusqlite::Error::SqliteFailure(_, Some(m))) => f.write_str(m),
            Self::Sql(e) => e.fmt(f),
            Self::NotAValue => f.write_str("A list or an object cannot be saved in this field"),
            Self::Closed => f.write_str("The database is closed"),
        }
    }
}
type Result<T> = std::result::Result<T, Error>;

/// `args![1, "text", value]` → the parameters of a statement
#[macro_export]
macro_rules! args {
    ($($e:expr),* $(,)?) => { &[$(::serde_json::Value::from($e)),*] };
}

pub struct Db {
    conn: Option<Connection>,
    file: PathBuf,
}

impl Db {
    /// Open (or create) a database, bring its schema up to date and make today's backup.
    pub fn open(paths: &Paths, file: &Path) -> Result<Self> {
        let conn = Connection::open(file)?;
        conn.busy_timeout(Duration::from_secs(3))?;
        conn.set_prepared_statement_cache_capacity(64);
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;")?;
        let db = Self { conn: Some(conn), file: file.to_owned() };
        let is_new = !db.has_table("clients")?;
        if !is_new {
            db.backup(paths); // before touching anything
        }
        db.exec(SCHEMA)?;
        for (table, column, def) in MIGRATIONS {
            if !db.columns(table)?.iter().any(|c| c == column) {
                db.exec(&format!("ALTER TABLE {table} ADD COLUMN {column} {def}"))?;
            }
        }
        db.exec("UPDATE projects SET priority = 'Medium' WHERE priority IS NULL; CREATE INDEX IF NOT EXISTS idx_cards_task ON board_cards(task_id);")?;
        Ok(db)
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    pub fn close(&mut self) {
        self.conn = None;
    }

    pub fn conn(&self) -> Result<&Connection> {
        self.conn.as_ref().ok_or(Error::Closed)
    }

    pub fn exec(&self, sql: &str) -> Result<()> {
        Ok(self.conn()?.execute_batch(sql)?)
    }

    pub fn has_table(&self, table: &str) -> Result<bool> {
        Ok(self.get("SELECT 1 AS x FROM sqlite_master WHERE type = 'table' AND name = ?", args![table])?.is_some())
    }

    fn columns(&self, table: &str) -> Result<Vec<String>> {
        let rows = self.all(&format!("PRAGMA table_info({table})"), &[])?;
        Ok(rows.iter().filter_map(|r| r["name"].as_str().map(str::to_owned)).collect())
    }

    /// Run an INSERT / UPDATE / DELETE; returns the id of the last inserted row.
    pub fn run(&self, sql: &str, params: &[Value]) -> Result<i64> {
        let conn = self.conn()?;
        conn.prepare_cached(sql)?.execute(rusqlite::params_from_iter(bind(params)?))?;
        Ok(conn.last_insert_rowid())
    }

    pub fn all(&self, sql: &str, params: &[Value]) -> Result<Vec<Row>> {
        let mut st = self.conn()?.prepare_cached(sql)?;
        let names: Vec<String> = st.column_names().into_iter().map(str::to_owned).collect();
        let mut rows = st.query(rusqlite::params_from_iter(bind(params)?))?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            let mut row = Row::with_capacity(names.len());
            for (i, name) in names.iter().enumerate() {
                row.insert(name.clone(), to_json(r.get_ref(i)?));
            }
            out.push(row);
        }
        Ok(out)
    }

    pub fn get(&self, sql: &str, params: &[Value]) -> Result<Option<Row>> {
        Ok(self.all(sql, params)?.into_iter().next())
    }

    /// The first column of the first row as a number (COUNT, MAX…).
    pub fn count(&self, sql: &str, params: &[Value]) -> Result<i64> {
        Ok(self.get(sql, params)?.and_then(|r| r.values().next().and_then(Value::as_i64)).unwrap_or(0))
    }

    /// Run `f` in a transaction: when it fails, nothing is saved.
    pub fn transaction<T, E: From<Error>>(&self, write: bool, f: impl FnOnce() -> std::result::Result<T, E>) -> std::result::Result<T, E> {
        let behavior = if write { TransactionBehavior::Immediate } else { TransactionBehavior::Deferred };
        let tx = rusqlite::Transaction::new_unchecked(self.conn()?, behavior).map_err(Error::from)?;
        let out = f()?; // dropping `tx` rolls back
        tx.commit().map_err(Error::from)?;
        Ok(out)
    }

    /// Keep a copy of the database per day (the last 7) in data/backups. Best effort.
    fn backup(&self, paths: &Paths) {
        let Some(base) = self.file.file_stem().map(|s| s.to_string_lossy().into_owned()) else { return };
        let dir = paths.data.join("backups");
        let file = dir.join(format!("{base}-{}.db", crate::value::today()));
        if file.exists() || std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        if self.run("VACUUM INTO ?", args![file.to_string_lossy().into_owned()]).is_err() {
            let _ = std::fs::remove_file(&file);
            return;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else { return };
        let prefix = format!("{base}-");
        let mut old: Vec<PathBuf> = entries
            .flatten()
            .filter(|e| { let n = e.file_name().to_string_lossy().into_owned(); n.starts_with(&prefix) && n.ends_with(".db") })
            .map(|e| e.path())
            .collect();
        old.sort();
        for f in old.iter().take(old.len().saturating_sub(BACKUPS)) {
            let _ = std::fs::remove_file(f);
        }
    }
}

fn bind(params: &[Value]) -> Result<Vec<Sql>> {
    params
        .iter()
        .map(|v| {
            Ok(match v {
                Value::Null => Sql::Null,
                Value::Bool(b) => Sql::Integer(i64::from(*b)),
                Value::Number(n) => n.as_i64().map_or_else(|| Sql::Real(n.as_f64().unwrap_or(0.0)), Sql::Integer),
                Value::String(s) => Sql::Text(s.clone()),
                Value::Array(_) | Value::Object(_) => return Err(Error::NotAValue),
            })
        })
        .collect()
}

fn to_json(v: ValueRef<'_>) -> Value {
    match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => Value::from(i),
        ValueRef::Real(r) => number(r),
        ValueRef::Text(t) | ValueRef::Blob(t) => Value::from(String::from_utf8_lossy(t)),
    }
}
