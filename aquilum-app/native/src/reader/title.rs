use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use super::text::{decode, numeric_entities, parse_xml};

const HEAD: u64 = 64 * 1024;

pub fn label(path: &Path) -> Option<String> {
    title(path).or_else(|| path.file_stem().map(|stem| stem.to_string_lossy().into_owned()))
}

fn title(path: &Path) -> Option<String> {
    static KNOWN: OnceLock<Mutex<HashMap<PathBuf, Option<String>>>> = OnceLock::new();
    let known = KNOWN.get_or_init(Mutex::default);
    if let Some(found) = known.lock().ok()?.get(path) {
        return found.clone();
    }
    let found = read(path).map(|raw| raw.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|title| !title.is_empty());
    known.lock().ok()?.insert(path.to_path_buf(), found.clone());
    found
}

fn read(path: &Path) -> Option<String> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    match extension.as_str() {
        "epub" => super::epub::Epub::open(std::fs::read(path).ok()?)?.title,
        "fb2" => fb2(&decode(&head(path)?)),
        "mobi" | "azw3" | "azw" | "prc" => mobi(&head(path)?),
        _ => None,
    }
}

fn head(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(HEAD).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

fn fb2(text: &str) -> Option<String> {
    let inner = text.split_once("<book-title")?.1.split_once('>')?.1.split_once("</book-title>")?.0;
    let wrapped = format!("<t>{}</t>", numeric_entities(inner));
    Some(parse_xml(&wrapped)?.root_element().text()?.to_owned())
}

fn mobi(data: &[u8]) -> Option<String> {
    let at = |offset: usize| Some(u32::from_be_bytes(data.get(offset..offset + 4)?.try_into().ok()?) as usize);
    let record = at(78)?;
    if data.get(record + 16..record + 20)? != b"MOBI" {
        return None;
    }
    let (offset, len) = (record + at(record + 84)?, at(record + 88)?);
    Some(String::from_utf8_lossy(data.get(offset..offset + len)?).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_format_gives_its_own_title() {
        let dir = crate::test_dir::tempdir();
        let write = |name: &str, bytes: &[u8]| {
            let path = dir.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let fb2 = "<?xml version=\"1.0\"?><FictionBook><description><title-info><book-title>Война   и\n мир &amp; &#171;эпилог&#187;</book-title></title-info></description><body/></FictionBook>";
        let mut pdb = vec![0u8; 78];
        pdb.extend(86u32.to_be_bytes());
        pdb.extend([0; 4]);
        let mut record = vec![0u8; 100];
        record[16..20].copy_from_slice(b"MOBI");
        record[84..88].copy_from_slice(&100u32.to_be_bytes());
        record[88..92].copy_from_slice(&(b"Kindle book".len() as u32).to_be_bytes());
        pdb.extend(record);
        pdb.extend(b"Kindle book");
        assert_eq!(title(&write("a.fb2", fb2.as_bytes())).as_deref(), Some("Война и мир & «эпилог»"));
        assert_eq!(title(&write("b.epub", &crate::reader::tests::sample_book("epub"))).as_deref(), Some("Reader fixture"));
        assert_eq!(title(&write("c.azw3", &pdb)).as_deref(), Some("Kindle book"));
        assert_eq!(title(&write("d.mobi", &crate::reader::tests::sample_book("mobi"))), None, "без заголовка MOBI имени нет");
        assert_eq!(title(&write("e.fb2", crate::reader::tests::sample_fb2().as_bytes())), None);
    }
}
