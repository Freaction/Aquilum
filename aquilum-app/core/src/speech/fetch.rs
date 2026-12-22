use super::store::Failure;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use ureq::Agent;

const CHUNK: usize = 64 * 1024;

pub(super) fn part(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".part");
    PathBuf::from(name)
}

pub(super) fn fetch(agent: &Agent, url: &str, target: &Path, sha256: &str, bytes: u64, step: &mut dyn FnMut(u64), cancel: &AtomicBool) -> Result<(), Failure> {
    let part = part(target);
    loop {
        let had = saved(&part);
        match write(agent, url, &part, bytes, step, cancel) {
            Ok(digest) if digest == sha256 => return fs::rename(&part, target).map_err(Failure::Disk),
            Ok(_) => {
                fs::remove_file(&part).map_err(Failure::Disk)?;
                if had == 0 {
                    return Err(Failure::Corrupt(url.to_owned()));
                }
            }
            Err(Failure::Network(_)) if saved(&part) > had => {}
            Err(failure) => return Err(failure),
        }
    }
}

fn saved(part: &Path) -> u64 {
    fs::metadata(part).map_or(0, |meta| meta.len())
}

fn write(agent: &Agent, url: &str, part: &Path, bytes: u64, step: &mut dyn FnMut(u64), cancel: &AtomicBool) -> Result<String, Failure> {
    let mut file = File::options().read(true).write(true).create(true).truncate(false).open(part).map_err(Failure::Disk)?;
    let mut buffer = vec![0; CHUNK];
    let (mut hasher, mut done) = (Sha256::new(), 0);
    while let read @ 1.. = file.read(&mut buffer).map_err(Failure::Disk)? {
        hasher.update(&buffer[..read]);
        done += read as u64;
    }
    if done < bytes {
        let request = agent.get(url);
        let request = if done > 0 { request.set("Range", &format!("bytes={done}-")) } else { request };
        let response = request.call().map_err(|error| Failure::Network(error.to_string()))?;
        if done > 0 && response.status() != 206 {
            file.set_len(0).and_then(|()| file.rewind()).map_err(Failure::Disk)?;
            (hasher, done) = (Sha256::new(), 0);
        }
        let mut reader = response.into_reader();
        loop {
            step(done);
            if cancel.load(Ordering::Relaxed) {
                return Err(Failure::Cancelled);
            }
            let read = reader.read(&mut buffer).map_err(|error| Failure::Network(error.to_string()))?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
            file.write_all(&buffer[..read]).map_err(Failure::Disk)?;
            done += read as u64;
        }
        file.sync_all().map_err(Failure::Disk)?;
    }
    step(done);
    Ok(hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
#[path = "fetch_tests.rs"]
mod tests;
