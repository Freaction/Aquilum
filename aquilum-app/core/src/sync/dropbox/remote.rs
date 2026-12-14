use super::*;

impl Remote for Dropbox {
    fn snapshot(&self) -> RemoteResult<(String, Vec<RemoteFile>)> {
        let cursor = self.cursor()?;
        Ok((cursor, self.list()?))
    }

    fn free(&self) -> RemoteResult<Option<u64>> {
        let usage: Usage = self.api.rpc("users/get_space_usage", &Value::Null)?;
        Ok(Some(usage.allocation.allocated.saturating_sub(usage.used)))
    }

    fn changed(&self, cursor: &str) -> RemoteResult<bool> {
        wait_for_changes(NOTIFY, cursor)
    }

    fn delta(&self, cursor: &str) -> RemoteResult<Option<Delta>> {
        let first = match self.api.rpc("files/list_folder/continue", &json!({ "cursor": cursor })) {
            Err(RemoteError::Missing) => return Ok(None),
            page => page?,
        };
        let root = key(&self.root);
        let (mut changed, mut removed) = (BTreeMap::new(), Vec::new());
        let cursor = self.api.pages(first, |entry| {
            match entry {
                Entry::File(metadata) => {
                    if let Some(file) = self.file(metadata) {
                        changed.insert(file.path.clone(), file);
                    }
                }
                Entry::Deleted { path_lower, .. } if path_lower == root => {
                    return Err(RemoteError::Failed(format!("папка {} пропала из Dropbox — проход остановлен", self.root)));
                }
                Entry::Deleted { path_display, .. } => {
                    if let Some(path) = self.relative(&path_display) {
                        let want = key(&path);
                        let folder = format!("{want}/");
                        changed.retain(|known, _| key(known) != want && !key(known).starts_with(&folder));
                        removed.push(path);
                    }
                }
                Entry::Folder { .. } => {}
            }
            Ok(())
        })?;
        Ok(Some(Delta { changed: changed.into_values().collect(), removed, cursor }))
    }

    fn download(&self, file: &RemoteFile, out: &mut dyn Write) -> RemoteResult<()> {
        let arg = json!({ "path": format!("rev:{}", file.rev) });
        let response = self.api.call(&format!("{CONTENT}files/download"), Some(&arg), Body::Empty)?;
        copy(&mut response.into_reader(), out)
    }

    fn upload(&self, path: &str, content: &dyn Content, modified: u64, replaces: Option<&RemoteFile>) -> RemoteResult<RemoteFile> {
        let mode = match replaces {
            Some(file) => json!({ ".tag": "update", "update": file.rev }),
            None => json!("add"),
        };
        let commit = json!({ "path": format!("{}/{path}", self.root), "mode": mode, "autorename": false, "strict_conflict": true, "mute": true, "client_modified": timestamp(modified) });
        let metadata = match content.byte_len() {
            length if length <= SINGLE_UPLOAD => json(self.api.call(&format!("{CONTENT}files/upload"), Some(&commit), Body::Bytes(content, 0..length))?)?,
            _ => self.upload_parts(content, commit)?,
        };
        self.file(metadata).ok_or_else(|| RemoteError::Failed(format!("Dropbox записал {path} вне папки синхронизации")))
    }

    fn delete(&self, file: &RemoteFile) -> RemoteResult<()> {
        match self.api.rpc::<Value>("files/delete_v2", &json!({ "path": format!("{}/{}", self.root, file.path), "parent_rev": file.rev })) {
            Err(RemoteError::Missing) => Ok(()),
            deleted => deleted.map(drop),
        }
    }

    fn find(&self, path: &str) -> RemoteResult<Option<RemoteFile>> {
        match self.api.rpc::<Metadata>("files/get_metadata", &json!({ "path": format!("{}/{path}", self.root) })) {
            Ok(metadata) => Ok(self.file(metadata)),
            Err(RemoteError::Missing) => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn checksum(&self, content: &dyn Content) -> io::Result<String> {
        content_hash(content)
    }
}
