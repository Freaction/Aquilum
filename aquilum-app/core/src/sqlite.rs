use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const PRAGMAS: &str = "PRAGMA journal_mode = WAL;
     PRAGMA synchronous = NORMAL;
     PRAGMA foreign_keys = ON;
     PRAGMA busy_timeout = 3000;
     PRAGMA journal_size_limit = 4194304;";

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let connection = Connection::open(path)?;
    if connection.query_row("PRAGMA auto_vacuum", [], |row| row.get::<_, i64>(0))? != 2 {
        connection.execute_batch("PRAGMA auto_vacuum = INCREMENTAL; VACUUM;")?;
    }
    connection.execute_batch(PRAGMAS)?;
    Ok(connection)
}

pub struct Reader {
    path: PathBuf,
    idle: Mutex<Option<Connection>>,
}

impl Reader {
    pub fn new(path: PathBuf) -> Self {
        Self { path, idle: Mutex::new(None) }
    }

    pub fn read<T, E: From<rusqlite::Error>>(&self, work: impl FnOnce(&Connection) -> Result<T, E>) -> Result<T, E> {
        let idle = self.idle.lock().ok().and_then(|mut idle| idle.take());
        let connection = match idle {
            Some(connection) => connection,
            None => Connection::open_with_flags(&self.path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?,
        };
        let result = work(&connection);
        if let Ok(mut idle) = self.idle.lock() {
            idle.get_or_insert(connection);
        }
        result
    }
}

#[cfg(test)]
pub fn memory() -> Connection {
    open(Path::new(":memory:")).expect("база в памяти")
}

pub fn maintain(connection: &Connection) -> rusqlite::Result<()> {
    connection.pragma(None, "incremental_vacuum", 0, |_| Ok(()))?;
    connection.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
}

#[cfg(test)]
mod tests {
    use super::{maintain, open, Reader};
    use rusqlite::Connection;

    fn marked(connection: &Connection) -> rusqlite::Result<i64> {
        connection.query_row("SELECT count(*) FROM sqlite_temp_master", [], |row| row.get(0))
    }

    fn mark(connection: &Connection) -> rusqlite::Result<i64> {
        connection.execute_batch("CREATE TEMP TABLE mark (x)")?;
        connection.query_row("SELECT count(*) FROM notes", [], |row| row.get(0))
    }

    #[test]
    fn a_reader_keeps_one_connection_between_reads_and_closes_it_when_dropped() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("notes.sqlite3");
        let writer = open(&path).unwrap();
        writer.execute_batch("CREATE TABLE notes (text TEXT); INSERT INTO notes VALUES ('a');").unwrap();
        let reader = Reader::new(path.clone());

        assert_eq!(reader.read(mark), Ok(1));
        assert_eq!(reader.read(marked), Ok(1), "второе чтение идёт по тому же соединению");
        writer.execute_batch("INSERT INTO notes VALUES ('b');").unwrap();
        let count = |connection: &Connection| connection.query_row("SELECT count(*) FROM notes", [], |row| row.get::<_, i64>(0));
        assert_eq!(reader.read(count), Ok(2), "сохранённое соединение видит новые записи");

        let nested = reader.read(|outer| Ok::<_, rusqlite::Error>((marked(outer)?, reader.read(marked)?, reader.read(count)?)));
        assert_eq!(nested, Ok((1, 0, 2)), "занятое соединение второму читателю не достаётся, он открывает своё");
        assert!(reader.read(|connection| connection.execute_batch("INSERT INTO notes VALUES ('c')")).is_err(), "читатель не пишет");
        assert_eq!(reader.read(count), Ok(2));

        let failed = reader.read(|connection| connection.execute_batch("SELECT * FROM missing"));
        assert!(failed.is_err());
        assert_eq!(reader.read(count), Ok(2), "после ошибки запроса читатель работает дальше");

        drop((reader, writer));
        for name in ["notes.sqlite3", "notes.sqlite3-wal", "notes.sqlite3-shm"] {
            let file = directory.path().join(name);
            assert!(!file.exists() || std::fs::remove_file(&file).is_ok(), "{name} никем не открыт");
        }
        assert!(Reader::new(path).read(count).is_err(), "файла нет: чтение отвечает ошибкой, а не создаёт базу");
    }

    fn pragma(connection: &rusqlite::Connection, name: &str) -> i64 {
        connection.query_row(&format!("PRAGMA {name}"), [], |row| row.get(0)).unwrap()
    }

    #[test]
    fn an_old_database_gains_incremental_vacuum_and_gives_back_every_free_page() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("old.sqlite3");
        let old = rusqlite::Connection::open(&path).unwrap();
        old.execute_batch("PRAGMA journal_mode = WAL; CREATE TABLE notes (text TEXT); INSERT INTO notes VALUES ('x');").unwrap();
        drop(old);

        let connection = open(&path).unwrap();
        assert_eq!(pragma(&connection, "auto_vacuum"), 2);
        connection.execute_batch("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000) INSERT INTO notes SELECT zeroblob(1000) FROM n; DELETE FROM notes;").unwrap();
        assert!(pragma(&connection, "freelist_count") > 400);

        maintain(&connection).unwrap();
        assert_eq!(pragma(&connection, "freelist_count"), 0);
    }
}
