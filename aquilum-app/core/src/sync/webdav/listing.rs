use crate::search::note_date::parse_at;
use crate::sync::http::copy;
use crate::sync::polled::Entry;
use crate::sync::{RemoteError, RemoteFile, RemoteResult};
use percent_encoding::percent_decode_str;
use roxmltree::{Document, Node};
use ureq::Response;
use url::Url;

const DAV: &str = "DAV:";
const MONTHS: &str = "JanFebMarAprMayJunJulAugSepOctNovDec";

pub fn decoded(path: &str) -> String {
    percent_decode_str(path).decode_utf8_lossy().into_owned()
}

fn body(response: Response) -> RemoteResult<String> {
    let mut bytes = Vec::new();
    copy(&mut response.into_reader(), &mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn multistatus(said: &str) -> RemoteResult<Document<'_>> {
    let listed = Document::parse(said).ok().filter(|document| document.root_element().has_tag_name((DAV, "multistatus")));
    listed.ok_or_else(|| RemoteError::Failed("сервер ответил не как WebDAV".into()))
}

pub fn entries(asked: &Url, response: Response) -> RemoteResult<Vec<Entry>> {
    parse(asked, &body(response)?)
}

pub fn free(response: Response) -> RemoteResult<Option<u64>> {
    quota(&body(response)?)
}

pub fn quota(said: &str) -> RemoteResult<Option<u64>> {
    let document = multistatus(said)?;
    Ok(document.descendants().filter(granted).find_map(|part| text(part, "quota-available-bytes")?.parse().ok()))
}

pub fn parse(asked: &Url, said: &str) -> RemoteResult<Vec<Entry>> {
    let document = multistatus(said)?;
    let answers: Vec<Node<'_, '_>> = document.descendants().filter(|node| node.has_tag_name((DAV, "response"))).collect();
    let found: Vec<Entry> = answers.iter().filter_map(|answer| entry(asked, *answer)).collect();
    if found.is_empty() && !answers.is_empty() {
        return Err(RemoteError::Missing);
    }
    Ok(found)
}

fn find<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.descendants().find(|inner| inner.has_tag_name((DAV, name)))
}

fn text<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    find(node, name)?.text().map(str::trim).filter(|text| !text.is_empty())
}

fn granted(part: &Node<'_, '_>) -> bool {
    part.has_tag_name((DAV, "propstat")) && text(*part, "status").map_or(true, |status| status.split_whitespace().nth(1).is_some_and(|code| code.starts_with('2')))
}

fn entry(asked: &Url, answer: Node<'_, '_>) -> Option<Entry> {
    let props: Vec<Node<'_, '_>> = answer.children().filter(granted).collect();
    let read = |name: &str| props.iter().find_map(|part| text(*part, name));
    let path = decoded(asked.join(text(answer, "href")?).ok()?.path());
    if props.is_empty() {
        return None;
    }
    if props.iter().any(|part| find(*part, "collection").is_some()) {
        return Some((path, None));
    }
    let size = read("getcontentlength").and_then(|size| size.parse().ok()).unwrap_or(0);
    let modified = read("getlastmodified").and_then(http_date).unwrap_or(0);
    let rev = read("getetag").map_or_else(|| format!("{modified}-{size}"), str::to_owned);
    Some((path, Some(RemoteFile { path: String::new(), id: String::new(), rev, checksum: String::new(), size, modified })))
}

fn http_date(text: &str) -> Option<u64> {
    let parts: Vec<&str> = text.split_whitespace().collect();
    let civil = match parts[..] {
        [_, day, month, year, time, ..] => format!("{year}-{}-{day} {time}", MONTHS.find(month)? / 3 + 1),
        [stamp] => stamp.trim_end_matches('Z').to_owned(),
        _ => return None,
    };
    parse_at(&civil, 0).map(|nanos| (nanos / 1_000_000) as u64)
}
