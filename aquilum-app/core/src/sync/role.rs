use super::remote::{Remote, RemoteError};
use super::SyncError;

pub const COPY: &str = ".aquilum-backup";
pub const MAIN: &str = ".aquilum-main";

pub fn settle(top: &dyn Remote, cached: bool, fresh: bool, used: impl FnOnce() -> Result<bool, SyncError>) -> Result<bool, SyncError> {
    let taken = cached && fresh;
    Ok(match (top.find(MAIN)?.is_some(), top.find(COPY)?.is_some()) {
        (true, _) if taken => return Err(RemoteError::Taken.into()),
        (true, _) => false,
        (_, true) => true,
        _ if taken && used()? => return Err(RemoteError::Taken.into()),
        _ if cached => {
            mark(top, COPY)?;
            true
        }
        _ => false,
    })
}

pub fn assign(top: &dyn Remote, backup: bool) -> Result<(), SyncError> {
    let (set, clear) = if backup { (COPY, MAIN) } else { (MAIN, COPY) };
    mark(top, set)?;
    unmark(top, clear)
}

fn mark(top: &dyn Remote, name: &str) -> Result<(), SyncError> {
    let empty: &[u8] = &[];
    match top.upload(name, &empty, 0, None) {
        Ok(_) | Err(RemoteError::Stale) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn unmark(top: &dyn Remote, name: &str) -> Result<(), SyncError> {
    match top.find(name)?.map(|file| top.delete(&file)) {
        None | Some(Ok(())) | Some(Err(RemoteError::Missing)) => Ok(()),
        Some(Err(error)) => Err(error.into()),
    }
}
