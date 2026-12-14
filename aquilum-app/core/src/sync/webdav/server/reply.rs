use super::{File, Manner, PLAIN};
use percent_encoding::utf8_percent_encode;

const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

fn date(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    let (mut year, mut left) = (1970, days);
    let long = |year: u64| if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) { 366 } else { 365 };
    while left >= long(year) {
        left -= long(year);
        year += 1;
    }
    let lengths = [31, long(year) - 337, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut month = 0;
    while left >= lengths[month] {
        left -= lengths[month];
        month += 1;
    }
    format!("{}, {:02} {} {year} {:02}:{:02}:{:02} GMT", DAYS[(days % 7) as usize], left + 1, MONTHS[month], rest / 3600, rest / 60 % 60, rest % 60)
}

impl Manner {
    pub fn tag(self, (_, _, version): &File) -> String {
        if self.quoted { format!("\"{version}\"") } else { format!("{version:040x}") }
    }

    pub fn named(self, xml: String) -> String {
        let colon = if self.prefix.is_empty() { "" } else { ":" };
        let (open, close, space) = (format!("<{}{colon}", self.prefix), format!("</{}{colon}", self.prefix), format!("xmlns{colon}{}=", self.prefix));
        xml.replace("<d:", &open).replace("</d:", &close).replace("xmlns:d=", &space)
    }

    pub fn response(self, origin: &str, path: &str, file: Option<&File>) -> String {
        let slash = if file.is_none() && (self.slashes || path.is_empty()) { "/" } else { "" };
        let href = format!("{}{}{}{slash}", if self.absolute { origin } else { "" }, self.shift, utf8_percent_encode(path, PLAIN));
        let props = match file {
            None => "<d:resourcetype><d:collection/></d:resourcetype>".to_owned(),
            Some(file) => {
                let tag = if self.etags { format!("<d:getetag>{}</d:getetag>", self.tag(file).replace('"', "&quot;")) } else { String::new() };
                format!("<d:resourcetype/><d:getcontentlength>{}</d:getcontentlength><d:getlastmodified>{}</d:getlastmodified>{tag}", file.0.len(), date(file.1))
            }
        };
        let missing = "<d:propstat><d:status>HTTP/1.1 404 Not Found</d:status><d:prop><d:quota-used-bytes/></d:prop></d:propstat>";
        format!("<d:response><d:href>{href}</d:href><d:propstat><d:status>HTTP/1.1 200 OK</d:status><d:prop>{props}</d:prop></d:propstat>{missing}</d:response>")
    }

    pub fn quota(self, path: &str, free: u64) -> String {
        let prop = format!("<d:quota-available-bytes>{free}</d:quota-available-bytes>");
        let href = utf8_percent_encode(path, PLAIN);
        self.named(format!(r#"<d:multistatus xmlns:d="DAV:"><d:response><d:href>{href}</d:href><d:propstat><d:prop>{prop}</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#))
    }
}
