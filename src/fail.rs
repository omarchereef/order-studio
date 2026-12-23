//! One error type for everything the person can see.
use crate::db;

#[derive(Debug, Clone, PartialEq)]
pub struct Fail(pub String);
pub type Res<T> = Result<T, Fail>;

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl From<&str> for Fail {
    fn from(s: &str) -> Self {
        Self(s.to_owned())
    }
}
impl From<String> for Fail {
    fn from(s: String) -> Self {
        Self(s)
    }
}
impl From<db::Error> for Fail {
    fn from(e: db::Error) -> Self {
        Self(e.to_string())
    }
}
impl From<std::io::Error> for Fail {
    fn from(e: std::io::Error) -> Self {
        Self(e.to_string())
    }
}
