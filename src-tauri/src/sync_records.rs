use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;
use std::collections::BTreeMap;

pub const KEYS: [&str; 4] = ["tasks", "sessions", "break-history-v5", "long-goals"];

pub fn migrate(db: &Connection) -> Result<(), String> {
    let tx = db.unchecked_transaction().map_err(super::err)?;
    tx.execute_batch(include_str!("sync_records.sql")).map_err(super::err)?;
    tx.commit().map_err(super::err)
}

// Normalize legacy IDs only before data reaches the frontend (load/import).
pub fn normalize(db: &Connection, raw: &str) -> Result<String, String> {
    let mut rows: Vec<Value> = serde_json::from_str(raw).map_err(super::err)?;
    for row in &mut rows {
        let obj = row.as_object_mut().ok_or("Invalid sync record")?;
        if obj.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()).is_none() {
            let id: String = db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0)).map_err(super::err)?;
            obj.insert("id".into(), Value::String(id));
        }
    }
    serde_json::to_string(&rows).map_err(super::err)
}

pub fn track(db: &Connection, key: &str, raw: &str) -> Result<(), String> {
    if !KEYS.contains(&key) { return Ok(()); }
    let rows: Vec<Value> = serde_json::from_str(raw).map_err(super::err)?;
    let mut incoming = BTreeMap::new();
    for row in rows {
        let id = row.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or("Missing sync record ID")?.to_owned();
        if incoming.insert(id, serde_json::to_string(&row).map_err(super::err)?).is_some() { return Err("Duplicate sync record ID".into()); }
    }
    let mut stmt = db.prepare("SELECT record_id,payload FROM sync_records WHERE collection=?1 AND deleted=0").map_err(super::err)?;
    let existing = stmt.query_map([key], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).map_err(super::err)?.collect::<Result<BTreeMap<_,_>,_>>().map_err(super::err)?;
    drop(stmt);
    for (id, payload) in &incoming {
        if existing.get(id) != Some(payload) { change(db,key,id,Some(payload.as_str()))?; }
    }
    for id in existing.keys() {
        if !incoming.contains_key(id) { change(db,key,id,None)?; }
    }
    Ok(())
}

fn change(db: &Connection, key: &str, id: &str, payload: Option<&str>) -> Result<(), String> {
    let deleted = i64::from(payload.is_none());
    let version: i64 = db.query_row("SELECT COALESCE(MAX(version),0)+1 FROM sync_changes", [], |r| r.get(0)).map_err(super::err)?;
    let device = super::sync_foundation::identity(db).map_err(super::err)?.device_id;
    db.execute("INSERT INTO sync_changes(collection,record_id,payload,deleted,device_id,version) VALUES (?1,?2,?3,?4,?5,?6)",params![key,id,payload,deleted,device,version]).map_err(super::err)?;
    let revision = db.last_insert_rowid();
    db.execute("INSERT INTO sync_records(collection,record_id,payload,deleted,revision,device_id,version) VALUES (?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(collection,record_id) DO UPDATE SET payload=excluded.payload,deleted=excluded.deleted,revision=excluded.revision,device_id=excluded.device_id,version=excluded.version",params![key,id,payload,deleted,revision,device,version]).map_err(super::err)?;
    Ok(())
}

pub fn seed(db: &Connection) -> Result<(), String> {
    for key in KEYS {
        let raw: String = db.query_row("SELECT value FROM storage WHERE key=?1",[key],|r|r.get(0)).optional().map_err(super::err)?.unwrap_or_else(|| "[]".into());
        let normalized = normalize(db,&raw)?;
        track(db,key,&normalized)?;
        if raw != normalized { db.execute("UPDATE storage SET value=?2 WHERE key=?1",params![key,normalized]).map_err(super::err)?; }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edits_and_deletions() {
        let db=Connection::open_in_memory().unwrap();
        super::super::sync_foundation::migrate(&db).unwrap();
        migrate(&db).unwrap();
        super::super::sync_merge::migrate(&db).unwrap();
        let raw=r#"[{"id":"a","done":false}]"#;
        track(&db,"tasks",raw).unwrap();
        track(&db,"tasks",raw).unwrap();
        track(&db,"tasks",r#"[{"id":"a","done":true}]"#).unwrap();
        track(&db,"tasks","[]").unwrap();
        assert_eq!(db.query_row("SELECT count(*) FROM sync_changes",[],|r|r.get::<_,i64>(0)).unwrap(),3);
        assert_eq!(db.query_row("SELECT deleted FROM sync_records",[],|r|r.get::<_,i64>(0)).unwrap(),1);
    }
}
