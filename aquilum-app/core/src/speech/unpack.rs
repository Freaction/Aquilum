use super::catalog::Library;
use super::fetch::part;
use bzip2::read::BzDecoder;
use std::fs::{self, File};
use std::io::{self, BufReader, ErrorKind};
use std::path::Path;

pub(super) fn unpack(archive: &Path, folder: &str, wanted: [&Library; 2], dir: &Path) -> io::Result<()> {
    let mut tar = tar::Archive::new(BzDecoder::new(BufReader::new(File::open(archive)?)));
    let mut left = wanted.len();
    for entry in tar.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.into_owned();
        let Some(library) = wanted.iter().find(|library| path.ends_with(Path::new(folder).join(library.name))) else {
            continue;
        };
        let target = dir.join(library.name);
        let part = part(&target);
        let copied = io::copy(&mut entry, &mut File::create(&part)?);
        if !matches!(copied, Ok(bytes) if bytes == library.bytes) {
            fs::remove_file(&part)?;
            return Err(copied.err().unwrap_or_else(|| ErrorKind::InvalidData.into()));
        }
        fs::rename(&part, &target)?;
        left -= 1;
        if left == 0 {
            return Ok(());
        }
    }
    Err(ErrorKind::NotFound.into())
}
