//! Order Studio: a local desktop manager for freelancers.
//!
//! * [`store`]: everything that can be done with the data, and its rules
//! * [`mcp`]: the same data for Claude, over stdio (`OrderStudio mcp`)
pub mod connect;
pub mod db;
pub mod fail;
pub mod instance;
pub mod invoice;
pub mod mcp;
pub mod paths;
pub mod pdf;
pub mod prefs;
pub mod session;
pub mod store;
pub mod ui;
pub mod update;
pub mod value;
pub mod workspaces;
