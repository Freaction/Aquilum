use std::path::Path;

use aquilum_core::web_agent::{TRANSFER_TIMEOUT, agent};

use super::dictionaries::{Files, Listed, PARTS, keep};

const PUBLISHED: [(&str, &str); 3] = [
    ("ru", "Goudron/ru-spelling-dictionary/cc0862387bdd1762d0261029c5d9a423b20896fa/ru_RU"),
    ("be", "LibreOffice/dictionaries/6cec1129014f23e9bc2c407ea82d2ae2a6c7fb83/be_BY/be-official"),
    ("bg ca cs cy de-AT de-CH de el en-AU en-CA en-GB en-ZA en eo es-AR es-BO es-CL es-CO es-CR es-CU es-DO es-EC es-GT es-HN es-MX es-NI es-PA es-PE es-PH es-PR es-PY es-SV es-US es-UY es-VE es et eu fa fo fr fur fy ga gd he hr hu hyw ie is it ka lb lt ltg lv mk nb nds nl nn oc pl pt-PT pt ro rw sk sl sr-Latn sr sv-FI sv tk uk vi", "wooorm/dictionaries/8cfea406b505e4d7df52d5a19bce525df98c54ab/dictionaries/{}/index"),
];

fn published(language: &str) -> Option<(&'static str, String)> {
    let fits = |name: &str| language.strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with('-'));
    let all = PUBLISHED.iter().flat_map(|(names, path)| names.split(' ').map(move |name| (name, path)));
    let (name, path) = all.filter(|(name, _)| fits(name)).max_by_key(|(name, _)| name.len())?;
    Some((name, format!("https://raw.githubusercontent.com/{}", path.replace("{}", name))))
}

pub(super) fn listed(folder: &Path, languages: &[String]) -> Vec<Listed> {
    let names = languages.iter().filter_map(|language| published(language));
    names.map(|(name, _)| Listed { name: name.to_owned(), files: Some(Files::of(folder, name)), on: true, fetched: true }).collect()
}

pub(super) fn fetch(folder: &Path, name: &str) -> Result<(), String> {
    published(name).map_or(Ok(()), |(_, source)| load(&source, folder, name))
}

fn load(source: &str, folder: &Path, name: &str) -> Result<(), String> {
    let agent = agent("spelling", TRANSFER_TIMEOUT);
    let part = |part: &&str| {
        let mut bytes = Vec::new();
        let answer = agent.get(&format!("{source}.{part}")).call().map_err(|error| error.to_string())?;
        answer.into_reader().read_to_end(&mut bytes).map_err(|error| error.to_string())?;
        Ok((format!("{name}.{part}"), bytes))
    };
    keep(folder, &PARTS.iter().map(part).collect::<Result<Vec<_>, String>>()?)
}

#[cfg(test)]
#[path = "fetched_tests.rs"]
mod tests;
