use super::*;
use crate::sync::mock::{refused, same};
use crate::sync::polled::Store;

#[test]
fn every_refusal_of_the_disk_means_the_same_as_in_every_other_cloud() {
    let failed = || RemoteError::Failed(String::new());
    let meanings = [
        (refused("404 Not Found", ""), RemoteError::Missing),
        (refused("409 Conflict", ""), RemoteError::Stale),
        (refused("412 Precondition Failed", ""), RemoteError::Stale),
        (refused("507 Insufficient Storage", r#"{"error":"DiskStorageQuotaExhaustedError"}"#), RemoteError::Full),
        (refused("400 Bad Request", r#"{"error":"FieldValidationError"}"#), failed()),
        (refused("403 Forbidden", r#"{"error":"ForbiddenError"}"#), failed()),
    ];
    for (reply, meant) in meanings {
        let (disk, server, _directory) = disk(vec![reply], "База");
        let error = disk.store.meta("Заметка.md").err().unwrap();
        assert!(same(&error, &meant), "ждали {meant:?}, пришло {error:?}");
        assert_eq!(untouched(server), 1, "окончательный отказ не повторяется");
    }
}
