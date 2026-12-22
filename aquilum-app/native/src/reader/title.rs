use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use aquilum_core::recent::Recent;

use super::text::{decode, numeric_entities, parse_xml};

const HEAD: u64 = 64 * 1024;
const RECENT: usize = 256;

static KNOWN: Mutex<Recent<PathBuf, Option<String>>> = Mutex::new(Recent::new(RECENT, usize::MAX));

pub fn forget_titles(gone: impl Fn(&Path) -> bool) {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner).retain(|path, _| !gone(path));
}

pub fn label(path: &Path) -> Option<String> {
    title(path).or_else(|| path.file_stem().map(|stem| stem.to_string_lossy().into_owned()))
}

fn title(path: &Path) -> Option<String> {
    if let Some(found) = KNOWN.lock().unwrap_or_else(PoisonError::into_inner).get(path) {
        return found.clone();
    }
    let found = read(path).map(|raw| raw.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|title| !title.is_empty());
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner).put(path.to_path_buf(), found.clone(), 0);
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
    fn a_replaced_book_gives_its_new_title_once_its_file_is_forgotten() {
        let dir = crate::test_dir::tempdir();
        let path = dir.path().join("книга.fb2");
        let write = |title: &str| std::fs::write(&path, format!("<FictionBook><description><title-info><book-title>{title}</book-title></title-info></description></FictionBook>")).unwrap();
        write("Первая");
        assert_eq!(title(&path).as_deref(), Some("Первая"));
        write("Вторая");
        assert_eq!(title(&path).as_deref(), Some("Первая"), "название читается один раз");
        forget_titles(|touched| touched == path);
        assert_eq!(title(&path).as_deref(), Some("Вторая"));
    }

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
