use super::super::error::UiStateError;
use rusqlite::Connection;

pub fn migrate_v10_to_v11(connection: &Connection) -> Result<(), UiStateError> {
    connection.execute_batch(
        "BEGIN IMMEDIATE;
         DROP TABLE IF EXISTS reader_states;
         PRAGMA user_version = 11;
         COMMIT;",
    )?;
    Ok(())
}
