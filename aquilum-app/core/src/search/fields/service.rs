use super::query;
use super::NoteFieldRows;
use crate::search::error::SearchError;
use crate::search::models::SearchIndexState;
use crate::search::service::SearchService;

impl SearchService {
    pub fn note_fields_for_filter(
        &self,
        workspace: &str,
        equals: &[(String, String)],
        has: &[String],
    ) -> Result<Option<NoteFieldRows>, SearchError> {
        let found = self.with_index(workspace, |open| {
            let status = open.progress.snapshot();
            if status.state != SearchIndexState::Ready || status.updating {
                return Ok(None);
            }
            open.metadata.read(|connection| {
                let paths = query::candidates(connection, equals, has)?;
                let mut fields = query::read(connection, &paths)?;
                Ok(Some(
                    paths
                        .into_iter()
                        .map(|path| {
                            let found = fields.remove(&path).unwrap_or_default();
                            (path, found)
                        })
                        .collect(),
                ))
            })
        });
        match found {
            Err(SearchError::Unavailable { .. } | SearchError::InvalidWorkspace { .. }) => Ok(None),
            found => found,
        }
    }
}
