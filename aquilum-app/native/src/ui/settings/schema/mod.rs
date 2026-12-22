use std::path::{Path, PathBuf};

use aquilum_core::files::deletions::{TrashedDeletion, deletion_page_impl};
use aquilum_core::files::trash::trash_state_impl;
use aquilum_core::history;
use aquilum_core::mcp::McpStatus;
use aquilum_core::sync::SyncStatus;
use aquilum_core::settings::models::{AppConfig, McpSettings};

use crate::i18n::{self, plural, t, t_with};
use crate::interface::{MAX_SCALE, MIN_SCALE, SCALE_STEP};

mod appearance;
mod button;
mod data;
mod dictation;
mod mcp;
mod number;
mod trouble;
mod section;
mod spelling;
mod support;
pub mod sync;
mod system;
#[cfg(test)]
mod tests;
mod trash;
mod types;

pub use button::{Button, ButtonIcon};
pub use data::templates_path;
pub use dictation::DictationState;
pub use mcp::new_token;
pub use number::*;
pub(crate) use trash::format_size;
pub use section::Section;
#[cfg(test)]
pub use system::update_row;
pub use types::*;

use appearance::*;
use data::*;
use dictation::*;
use mcp::*;
use sync::*;
pub use support::READER_FLOWS;
use spelling::*;
use support::*;
use system::*;
use trash::*;

pub fn blocks(section: Section, config: &AppConfig, ctx: &Context) -> Vec<Block> {
    match section {
        Section::Ui => ui(config, ctx),
        Section::Editor => editor(config),
        Section::Spelling => spelling(config, ctx),
        Section::Reader => reader(config),
        Section::Data => [templates(config, ctx), files(config)].into_iter().flatten().collect(),
        Section::Analysis => analysis(config),
        Section::Mcp => mcp(config, ctx),
        Section::History => history(config, ctx),
        Section::Trash => trash(config, ctx),
        Section::Sync => sync(config, ctx),
        Section::Dictation => dictation(config, ctx),
        Section::System => system(config, ctx),
        Section::Shortcuts => shortcuts(),
    }
}
