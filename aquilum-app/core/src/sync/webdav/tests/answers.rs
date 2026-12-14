use crate::sync::polled::Entry;
use crate::sync::webdav::listing::parse;
use crate::sync::{RemoteError, RemoteFile};
use url::Url;

const MAIL_ROOT: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:multistatus xmlns:d="DAV:">
	<d:response>
		<d:href>/</d:href>
		<d:propstat>
			<d:status>HTTP/1.1 200 OK</d:status>
			<d:prop>
					<d:displayname>Cloud</d:displayname>
					<d:resourcetype><d:collection/></d:resourcetype>
			</d:prop>
		</d:propstat>
	</d:response>
	<d:response>
		<d:href>/Process%20Hacker</d:href>
		<d:propstat>
			<d:status>HTTP/1.1 200 OK</d:status>
			<d:prop>
					<d:displayname>Process Hacker</d:displayname>
					<d:resourcetype><d:collection/></d:resourcetype>
			</d:prop>
		</d:propstat>
	</d:response>
</d:multistatus>"#;
const NEW_YEAR: u64 = 1_767_225_600_000;

fn read(xml: &str) -> Result<Vec<Entry>, RemoteError> {
    parse(&Url::parse("https://cloud.example/dav/").unwrap(), xml)
}

fn file(props: &str) -> RemoteFile {
    let xml = format!(r#"<D:multistatus xmlns:D="DAV:"><D:response><D:href>/dav/a.md</D:href><D:propstat><D:prop>{props}</D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response></D:multistatus>"#);
    read(&xml).unwrap().remove(0).1.unwrap()
}

fn dated(date: &str) -> u64 {
    file(&format!("<D:getlastmodified>{date}</D:getlastmodified>")).modified
}

#[test]
fn the_answer_of_mail_ru_lists_folders_that_have_no_slash_at_the_end() {
    let found = read(MAIL_ROOT).unwrap();

    assert_eq!(found.iter().map(|(path, file)| (path.as_str(), file.is_none())).collect::<Vec<_>>(), [("/", true), ("/Process Hacker", true)]);
}

#[test]
fn a_file_is_read_through_padding_refused_properties_and_foreign_namespaces() {
    let xml = r#"<multistatus xmlns="DAV:" xmlns:a="DAV:" xmlns:x="urn:other">
        <response>
            <href> https://other.example/dav/%D0%9F%D0%B0%D0%BF%D0%BA%D0%B0/a%20b.md </href>
            <a:propstat><a:status>HTTP/1.1 404 Not Found</a:status><a:prop><a:getetag>"не тот"</a:getetag><a:resourcetype><a:collection/></a:resourcetype></a:prop></a:propstat>
            <propstat>
                <prop><x:getetag>чужой</x:getetag><getetag> 0a1b </getetag><getcontentlength> 12 </getcontentlength><getlastmodified> Thu, 01 Jan 2026 00:00:00 GMT </getlastmodified><resourcetype/></prop>
                <status>HTTP/1.1 200</status>
            </propstat>
        </response>
    </multistatus>"#;

    let (path, file) = read(xml).unwrap().remove(0);
    let file = file.unwrap();

    assert_eq!((path.as_str(), file.rev.as_str(), file.size, file.modified), ("/dav/Папка/a b.md", "0a1b", 12, NEW_YEAR));
}

#[test]
fn dates_are_read_in_the_shapes_servers_use() {
    for date in ["Thu, 01 Jan 2026 00:00:00 GMT", "Thu, 1 Jan 2026 00:00:00 +0000", "2026-01-01T00:00:00Z"] {
        assert_eq!(dated(date), NEW_YEAR, "{date}");
    }
    assert_eq!(dated("Thu Jan  1 00:00:00 2026"), 0);
}

#[test]
fn a_file_without_a_tag_gets_its_version_from_the_date_and_the_size() {
    let bare = file("<D:getcontentlength>7</D:getcontentlength><D:getlastmodified>Thu, 01 Jan 2026 00:00:00 GMT</D:getlastmodified><D:getetag/>");

    assert_eq!(bare.rev, format!("{NEW_YEAR}-7"));
}

#[test]
fn an_answer_that_only_refuses_means_there_is_nothing_there() {
    let nginx = r#"<D:multistatus xmlns:D="DAV:"><D:response><D:href>/dav/a.md</D:href><D:propstat><D:prop><D:getetag/></D:prop><D:status>HTTP/1.1 404 Not Found</D:status></D:propstat></D:response></D:multistatus>"#;
    let short = r#"<D:multistatus xmlns:D="DAV:"><D:response><D:href>/dav/a.md</D:href><D:status>HTTP/1.1 404 Not Found</D:status></D:response></D:multistatus>"#;

    assert!(matches!(read(nginx), Err(RemoteError::Missing)));
    assert!(matches!(read(short), Err(RemoteError::Missing)));
}

#[test]
fn an_empty_answer_is_empty_and_a_page_that_is_not_an_answer_is_an_error() {
    assert!(read(r#"<d:multistatus xmlns:d="DAV:"/>"#).unwrap().is_empty());
    for page in ["<html><body>Вход</body></html>", r#"<multistatus xmlns="urn:other"/>"#, "не XML", ""] {
        assert!(matches!(read(page), Err(RemoteError::Failed(_))), "{page}");
    }
}

#[test]
fn the_address_comes_from_the_preset_of_the_cloud_and_from_what_was_typed() {
    use crate::sync::webdav::{Credentials, ANY, MAIL, NEXTCLOUD};
    let address = |preset: &str, typed: &str, user: &str| Credentials::new(preset, typed, user, "пароль").map(|login| login.owner());
    let nextcloud = "https://cloud.example.com/remote.php/dav/files/ivan/Aquilum\nivan";
    assert_eq!(address(MAIL, "что угодно", " name@mail.ru ").unwrap(), "https://webdav.cloud.mail.ru/Aquilum\nname@mail.ru");
    for typed in ["cloud.example.com", " https://cloud.example.com/ ", "https://cloud.example.com/remote.php/dav/files/ivan/", "cloud.example.com/remote.php/dav/files/other/Документы"] {
        assert_eq!(address(NEXTCLOUD, typed, "ivan").unwrap(), nextcloud, "{typed}");
    }
    assert_eq!(address(NEXTCLOUD, "http://192.168.1.5:8080/cloud", "Иван П@дом").unwrap(), "http://192.168.1.5:8080/cloud/remote.php/dav/files/%D0%98%D0%B2%D0%B0%D0%BD%20%D0%9F%40%D0%B4%D0%BE%D0%BC/Aquilum\nИван П@дом");
    assert_eq!(address(ANY, "example.com/remote.php/dav/files/ivan/Notes/", "ivan").unwrap(), "https://example.com/remote.php/dav/files/ivan/Notes\nivan");
    for (preset, typed) in [(NEXTCLOUD, ""), (NEXTCLOUD, " / "), (ANY, ""), (ANY, "ftp://example.com"), ("", "example.com")] {
        assert!(address(preset, typed, "ivan").is_err(), "{preset} {typed}");
    }
}
