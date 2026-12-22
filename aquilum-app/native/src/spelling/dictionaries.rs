use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use encoding_rs::{Encoding, UTF_8};
use spellbook::Dictionary;

use super::engines::{Answer, Checker};
use super::languages::{base, script, title};
use crate::i18n::{t, t_with};
use crate::reader::zip::Zip;

pub const EXTENSIONS: &[&str] = &["oxt", "xpi", "zip", "dic", "aff"];
pub(super) const PARTS: [&str; 2] = ["dic", "aff"];

#[derive(Clone, Debug, PartialEq)]
pub struct Files {
    pub folder: PathBuf,
    pub stamps: [Option<SystemTime>; 2],
}

impl Files {
    pub(super) fn of(folder: &Path, name: &str) -> Self {
        Files { folder: folder.to_owned(), stamps: [0, 1].map(|at| place(folder, name, at).metadata().and_then(|about| about.modified()).ok()) }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    pub name: String,
    pub files: Option<Files>,
    pub on: bool,
    pub fetched: bool,
}

impl Listed {
    pub fn uploaded(&self) -> bool {
        self.files.is_some() && !self.fetched
    }

    pub fn awaited(&self) -> bool {
        self.fetched && self.on && self.missing().is_some()
    }

    pub fn id(&self) -> String {
        if self.uploaded() { self.name.clone() } else { format!("system/{}", base(&self.name)) }
    }

    pub fn title(&self) -> String {
        title(&self.name).map_or_else(|| self.name.clone(), str::to_owned)
    }

    pub fn missing(&self) -> Option<&'static str> {
        PARTS.into_iter().zip(self.files.as_ref()?.stamps).find(|(_, stamp)| stamp.is_none()).map(|(part, _)| part)
    }
}

impl Checker for Dictionary {
    fn answers(&mut self, words: &[&str]) -> Vec<Answer> {
        words.iter().map(|word| self.check(word).into()).collect()
    }

    fn fixes(&mut self, word: &str) -> Vec<String> {
        let mut fixes = Vec::new();
        self.suggester().with_ngram_suggestions(false).suggest(word, &mut fixes);
        fixes
    }
}

fn encoding(rules: &[u8]) -> &'static Encoding {
    let label = rules.split(|&byte| byte == b'\n').find_map(|line| line.strip_prefix(b"SET ")).unwrap_or_default().trim_ascii();
    Encoding::for_label(label.strip_prefix(b"microsoft-").unwrap_or(label)).unwrap_or(UTF_8)
}

pub(super) type Opened = (Vec<u32>, Box<dyn Checker>);

fn parse(rules: &[u8], words: &[u8]) -> Result<Opened, String> {
    let encoding = encoding(rules);
    let [rules, mut words] = [rules, words].map(|bytes| encoding.decode(bytes).0.into_owned());
    if !words.lines().next().is_some_and(|first| first.trim().parse::<usize>().is_ok()) {
        words.insert_str(0, "0\n");
    }
    let mut letters: HashMap<u32, usize> = HashMap::new();
    for first in words.lines().filter_map(|line| line.chars().next()).filter(|c| c.is_alphabetic()) {
        *letters.entry(script(first)).or_default() += 1;
    }
    let enough = letters.values().sum::<usize>() / 10;
    let judges: Vec<u32> = letters.into_iter().filter(|&(_, count)| count > enough).map(|(script, _)| script).collect();
    if judges.is_empty() {
        return Err(t("settings.spelling.empty"));
    }
    let dictionary = Dictionary::new(&rules, &words).map_err(|error| error.to_string())?;
    Ok((judges, Box::new(dictionary)))
}

fn place(folder: &Path, name: &str, at: usize) -> PathBuf {
    folder.join(format!("{name}.{}", PARTS[at]))
}

pub(super) fn open(folder: &Path, name: &str) -> Result<Opened, String> {
    let [words, rules] = [0, 1].map(|at| std::fs::read(place(folder, name, at)));
    parse(&rules.unwrap_or_default(), &words.map_err(|error| error.to_string())?)
}

fn part(path: &str) -> Option<(&str, usize)> {
    let (name, extension) = path.rsplit(['/', '\\']).next()?.rsplit_once('.')?;
    let at = PARTS.iter().position(|part| extension.eq_ignore_ascii_case(part))?;
    (!name.starts_with("hyph_") && !name.starts_with("th_")).then_some((name, at))
}

pub(super) fn list(folders: &[PathBuf]) -> Vec<Listed> {
    let mut found: BTreeMap<String, Files> = BTreeMap::new();
    for folder in folders {
        let mut here: BTreeMap<String, [Option<SystemTime>; 2]> = BTreeMap::new();
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            if let Some((name, at)) = part(&entry.file_name().to_string_lossy()) {
                here.entry(name.to_owned()).or_default()[at] = entry.metadata().and_then(|about| about.modified()).ok();
            }
        }
        for (name, stamps) in here {
            let whole = |stamps: &[Option<SystemTime>; 2]| stamps.iter().flatten().count();
            if found.get(&name).is_none_or(|other| whole(&other.stamps) < whole(&stamps)) {
                found.insert(name, Files { folder: folder.clone(), stamps });
            }
        }
    }
    found.into_iter().map(|(name, files)| Listed { name, files: Some(files), on: true, fetched: false }).collect()
}

pub(super) fn remove(folder: &Path, name: &str) {
    for at in 0..PARTS.len() {
        let _ = std::fs::remove_file(place(folder, name, at));
    }
}

fn unpack(file: &Path) -> std::io::Result<Vec<(String, Vec<u8>)>> {
    if part(&file.to_string_lossy()).is_some() {
        let beside: BTreeSet<PathBuf> = PARTS.map(|part| file.with_extension(part)).into_iter().filter(|path| path.exists()).chain([file.to_owned()]).collect();
        return beside.into_iter().map(|path| Ok((path.to_string_lossy().into_owned(), std::fs::read(path)?))).collect();
    }
    let archive = Zip::new(std::fs::read(file)?);
    Ok(archive.iter().flat_map(|archive| archive.names().filter(|name| part(name).is_some()).filter_map(|name| Some((name.to_owned(), archive.read(name)?)))).collect())
}

pub(super) fn import(folder: &Path, file: &Path) -> Result<(), String> {
    let shown = file.file_name().unwrap_or_default().to_string_lossy();
    let kept = unpack(file).map_err(|error| error.to_string()).and_then(|files| keep(folder, &files));
    kept.map_err(|reason| t_with("settings.spelling.failed", &[("file", &shown), ("reason", &reason)]))
}

pub(super) fn keep(folder: &Path, files: &[(String, Vec<u8>)]) -> Result<(), String> {
    let parts: HashMap<(&str, usize), &[u8]> = files.iter().filter_map(|(path, bytes)| Some((part(path)?, bytes.as_slice()))).collect();
    let names: BTreeSet<&str> = parts.keys().map(|(name, _)| *name).collect();
    if names.is_empty() {
        return Err(t("settings.spelling.empty"));
    }
    for name in &names {
        let [words, rules] = [0, 1].map(|at| parts.get(&(*name, at)).map(|bytes| bytes.to_vec()).or_else(|| std::fs::read(place(folder, name, at)).ok()));
        if let Some(words) = words {
            parse(&rules.unwrap_or_default(), &words)?;
        }
    }
    let written = std::fs::create_dir_all(folder).and_then(|()| parts.iter().try_for_each(|(&(name, at), bytes)| std::fs::write(place(folder, name, at), bytes)));
    written.map_err(|error| error.to_string())
}
