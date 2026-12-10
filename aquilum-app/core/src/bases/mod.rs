pub mod links;

use crate::app_core::Core;
use crate::search::models::{Backlink, WikiLinkResolution};
use crate::search::paths::{canonical_path, roots_ending_with, strip_root};
use crate::search::wiki::target::base_part;
use crate::search::error::SearchError;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub enum Elsewhere<'a> {
    Base(PathBuf, &'a str),
    Twins(&'a str),
    Unknown(&'a str),
}

pub fn elsewhere<'a>(bases: &[PathBuf], raw: &'a str) -> Option<Elsewhere<'a>> {
    let (name, inner) = base_part(raw)?;
    Some(match roots_ending_with(bases, name).as_slice() {
        [root] => Elsewhere::Base(root.to_path_buf(), inner),
        [] => Elsewhere::Unknown(name),
        _ => Elsewhere::Twins(name),
    })
}

impl Core {
    pub fn bases(&self) -> Vec<PathBuf> {
        self.known_roots().into_iter().filter(|root| root.is_dir()).collect()
    }

    pub fn elsewhere<'a>(&self, raw: &'a str) -> Option<Elsewhere<'a>> {
        elsewhere(&self.bases(), raw)
    }

    pub fn backlinks(&self, workspace: &str, document: &str) -> Result<Vec<Backlink>, SearchError> {
        let mut found = self.search.backlinks(workspace, document)?;
        found.extend(self.links_into(&self.bases(), &canonical_path(Path::new(document))));
        Ok(found)
    }

    pub fn resolve_wiki_links(&self, workspace: &str, source: &str, targets: &[String]) -> Result<WikiLinkResolution, SearchError> {
        let mut found = self.search.resolve_wiki_links(workspace, source, targets)?;
        let roots = self.bases();
        for (target, path) in targets.iter().zip(&mut found.paths).filter(|(_, path)| path.is_none()) {
            *path = self.resolve_elsewhere(&roots, Path::new(source), target).map(|path| path.to_string_lossy().into_owned());
        }
        Ok(found)
    }

    pub fn suggest_notes(&self, workspace: &str, query: &str, limit: usize) -> Result<Vec<String>, SearchError> {
        let titles = |workspace: &str, query: &str| self.search.suggest_notes(workspace, query, limit).map(|notes| notes.into_iter().map(|note| note.title));
        let Some(Elsewhere::Base(root, inner)) = self.elsewhere(query) else { return Ok(titles(workspace, query)?.collect()) };
        let (root, typed) = (root.to_string_lossy(), &query[..query.len() - inner.len()]);
        self.search.open_guest(&root)?;
        Ok(titles(&root, inner)?.map(|title| format!("{typed}{title}")).collect())
    }

    pub fn resolve_wiki_link(&self, workspace: &Path, source: &Path, raw: &str) -> Option<PathBuf> {
        self.search.resolve_wiki_link(workspace, source, raw).or_else(|| self.resolve_elsewhere(&self.bases(), source, raw))
    }

    fn resolve_elsewhere(&self, roots: &[PathBuf], source: &Path, raw: &str) -> Option<PathBuf> {
        let Some(Elsewhere::Base(root, inner)) = elsewhere(roots, raw) else { return None };
        let source = if strip_root(&root, source).is_some() { source } else { root.as_path() };
        self.search.resolve_wiki_link(&root, source, inner)
    }
}

#[cfg(test)]
mod tests;
