//! The Aquilum core: notes on disk, documents, search, history, settings and UI state, with no
//! knowledge of the UI that hosts it.

pub mod app_core;
pub mod bases;
pub mod documents;
pub mod files;
pub mod history;
mod http;
pub mod link_title;
pub mod log;
pub mod markdown;
pub mod mcp;
pub mod recent;
pub mod migration;
pub mod paths;
pub mod progress;
pub mod search;
pub mod settings;
pub mod speech;
pub(crate) mod sqlite;
pub mod sync;
pub mod text;
pub mod threads;
pub mod ui_state;
pub mod web_agent;
pub mod wikixiv;

pub use app_core::{Core, CoreEvent, EventSink, TaskFailed};
