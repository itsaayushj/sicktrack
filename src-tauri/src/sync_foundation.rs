use rusqlite::Connection;
use serde::Serialize;

const SCHEMA: &str = include_str!("sync_foundation.sql");

#[derive(Serialize)]
pub struct Identity {
    pub device_id: String,
    pub schema_version: i64,
}

pub fn migrate(db: &Connection) -> rusqlite::Result<()> {
    let tx = db.unchecked_transaction()?;
    tx.execute_batch(SCHEMA)?;
    tx.commit()
}

pub fn identity(db: &Connection) -> rusqlite::Result<Identity> {
    db.query_row("SELECT device_id, schema_version FROM sync_identity WHERE singleton = 1", [], |row| {
        Ok(Identity { device_id: row.get(0)?, schema_version: row.get(1)? })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_preserves_data_and_identity() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE storage(key TEXT PRIMARY KEY,value TEXT NOT NULL); INSERT INTO storage VALUES ('sessions','[]');").unwrap();
        migrate(&db).unwrap();
        let first = identity(&db).unwrap();
        migrate(&db).unwrap();
        assert_eq!(first.device_id, identity(&db).unwrap().device_id);
        assert_eq!(first.device_id.len(), 32);
        assert_eq!(db.query_row("SELECT value FROM storage WHERE key='sessions'", [], |r| r.get::<_,String>(0)).unwrap(), "[]");
    }
}
