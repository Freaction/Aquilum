use crate::search::note_date::to_civil_at;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const FILE: &str = "crash.log";
const LIMIT: u64 = 1024 * 1024;

pub fn write(file: &Path, offset_seconds: i64, message: &str) {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_nanos() as i64);
    let (year, month, day, inside) = to_civil_at(nanos, offset_seconds);
    let time = format!("{:02}:{:02}:{:02}", inside / 3600, inside % 3600 / 60, inside % 60);
    append(file, &format!("[{year:04}-{month:02}-{day:02} {time}] {message}\n"));
}

pub fn append(file: &Path, entry: &str) {
    let full = fs::metadata(file).is_ok_and(|meta| meta.len() > LIMIT);
    if let Ok(mut log) = OpenOptions::new().create(true).write(true).append(!full).truncate(full).open(file) {
        let _ = log.write_all(entry.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::{append, write, LIMIT};
    use std::fs;

    #[test]
    fn a_full_log_starts_over_instead_of_growing() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join(super::FILE);
        fs::write(&file, vec![b'x'; LIMIT as usize + 1]).unwrap();

        append(&file, "новая запись\n");
        append(&file, "ещё одна\n");

        assert_eq!(fs::read_to_string(&file).unwrap(), "новая запись\nещё одна\n");
    }

    #[test]
    fn an_entry_carries_the_local_date_and_time() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join(super::FILE);

        write(&file, 3 * 3600, "синхронизация: проверка");

        let line = fs::read_to_string(&file).unwrap();
        let (stamp, message) = line.split_once("] ").unwrap();
        assert_eq!((stamp.len(), message), ("[2026-12-09 20:00:00".len(), "синхронизация: проверка\n"));
        assert!(stamp.starts_with("[20") && stamp.as_bytes()[11] == b' ', "{line}");
    }
}
