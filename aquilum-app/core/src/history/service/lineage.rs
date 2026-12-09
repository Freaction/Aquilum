use super::save::matches;
use crate::files::document::{hash_bytes, text_from_bytes};
use crate::history::delta;
use crate::history::rebuild::{is_delta, rebuild};
use crate::history::store::{self, VersionFile};
use crate::text::content::{self, read_bytes, Content};
use std::path::Path;

pub fn common(dir: &Path, ours: &[u8], theirs: &[u8]) -> Option<String> {
    let versions = store::versions(dir);
    let ours = lineage(dir, &versions, ours)?;
    let theirs = lineage(dir, &versions, theirs)?;
    let base = theirs.iter().find(|id| ours.contains(id))?;
    let rebuilt = rebuild(dir, base).ok()?;
    text_from_bytes(read_bytes(&rebuilt, 0..rebuilt.byte_len()).ok()?).ok()
}

fn lineage(dir: &Path, versions: &[VersionFile], bytes: &[u8]) -> Option<Vec<String>> {
    let hash = hash_bytes(bytes);
    let version = versions.iter().rev().find(|version| matches(dir, &version.id, bytes.len(), || Some(hash.clone())))?;
    let rebuilt = rebuild(dir, &version.id).ok()?;
    if content::hash(&rebuilt).ok()? != hash {
        return None;
    }
    let mut chain = vec![version.id.clone()];
    while let Some(base) = chain.last().filter(|id| is_delta(id)).and_then(|id| delta::read(&dir.join(id)).ok()).and_then(|delta| delta.base) {
        chain.push(base);
    }
    Some(chain)
}

#[cfg(test)]
#[path = "lineage_tests.rs"]
mod tests;
