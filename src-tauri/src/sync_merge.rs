use rusqlite::{Connection, OptionalExtension, params};
use serde::{Serialize, Deserialize};
use serde_json::Value;
use super::err;

pub fn migrate(db: &Connection) -> Result<(), String> {
    let tx = db.unchecked_transaction().map_err(err)?;
    let version = super::sync_foundation::identity(&tx).map_err(err)?.schema_version;
    if version == 2 {
        tx.execute_batch("ALTER TABLE sync_records ADD COLUMN version INTEGER NOT NULL DEFAULT 0;
            ALTER TABLE sync_changes ADD COLUMN version INTEGER NOT NULL DEFAULT 0;
            UPDATE sync_records SET version=revision;
            UPDATE sync_changes SET version=revision;
            UPDATE sync_identity SET schema_version=3 WHERE schema_version=2;").map_err(err)?;
    } else if version != 3 { return Err("Unsupported sync schema".into()); }
    tx.commit().map_err(err)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Change {
    pub collection: String,
    pub record_id: String,
    pub payload: Option<Value>,
    pub version: i64,
    pub device_id: String,
}

// Not exposed to frontend/network yet: caller must refresh frontend state before writes resume.
#[allow(dead_code)]
pub fn merge(db: &mut Connection, changes: &[Change]) -> Result<usize,String> {
    let tx = db.transaction().map_err(err)?;
    let mut count = 0;
    for c in changes {
        if !super::sync_records::KEYS.contains(&c.collection.as_str()) || c.record_id.is_empty() || c.device_id.is_empty() || c.version <= 0 || c.version >= i64::MAX-1 { return Err("Invalid change".into()); }
        if let Some(p) = &c.payload {
            if p.get("id").and_then(Value::as_str) != Some(c.record_id.as_str()) { return Err("Payload ID mismatch".into()); }
        }
        let deleted = i64::from(c.payload.is_none());
        let payload = c.payload.as_ref().map(serde_json::to_string).transpose().map_err(err)?;
        let old: Option<(i64,i64,String,Option<String>)> = tx.query_row("SELECT version,deleted,device_id,payload FROM sync_records WHERE collection=?1 AND record_id=?2",params![c.collection,c.record_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(err)?;
        if let Some((v,d,device,p)) = old {
            let incoming = (c.version,deleted,c.device_id.as_str());
            let existing = (v,d,device.as_str());
            if incoming == existing && p != payload { return Err("Conflicting payload for identical version".into()); }
            if incoming <= existing { continue; }
        }
        tx.execute("INSERT INTO sync_changes(collection,record_id,payload,deleted,device_id,version) VALUES (?1,?2,?3,?4,?5,?6)",params![c.collection,c.record_id,payload,deleted,c.device_id,c.version]).map_err(err)?;
        let revision = tx.last_insert_rowid();
        tx.execute("INSERT INTO sync_records(collection,record_id,payload,deleted,revision,device_id,version) VALUES (?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(collection,record_id) DO UPDATE SET payload=excluded.payload,deleted=excluded.deleted,revision=excluded.revision,device_id=excluded.device_id,version=excluded.version",params![c.collection,c.record_id,payload,deleted,revision,c.device_id,c.version]).map_err(err)?;
        count += 1;
    }
    for key in super::sync_records::KEYS {
        let mut stmt = tx.prepare("SELECT payload FROM sync_records WHERE collection=?1 AND deleted=0 ORDER BY revision").map_err(err)?;
        let rows = stmt.query_map([key], |r|r.get::<_,String>(0)).map_err(err)?.collect::<Result<Vec<_>,_>>().map_err(err)?;
        let values = rows.iter().map(|s|serde_json::from_str::<Value>(s)).collect::<Result<Vec<_>,_>>().map_err(err)?;
        tx.execute("INSERT INTO storage(key,value) VALUES (?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,serde_json::to_string(&values).map_err(err)?]).map_err(err)?;
    }
    tx.commit().map_err(err)?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn db() -> Connection {
        let db=Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE storage(key TEXT PRIMARY KEY,value TEXT NOT NULL)").unwrap();
        super::super::sync_foundation::migrate(&db).unwrap();
        super::super::sync_records::migrate(&db).unwrap();
        migrate(&db).unwrap(); migrate(&db).unwrap(); db
    }
    fn change(id:&str, version:i64, device:&str, deleted:bool)->Change {
        Change {collection:"tasks".into(),record_id:id.into(),version,device_id:device.into(),payload:if deleted {None} else {Some(serde_json::json!({"id":id,"name":device}))}}
    }
    #[test]
    fn convergence_and_duplicates() {
        let mut a=db(); let mut b=db();
        let changes=vec![change("a",1,"pc",false),change("a",1,"phone",false),change("a",1,"pc",true),change("b",2,"phone",false)];
        merge(&mut a,&changes).unwrap();
        merge(&mut b,&changes.iter().cloned().rev().collect::<Vec<_>>()).unwrap();
        let state=|db:&Connection|db.query_row("SELECT value FROM storage WHERE key='tasks'",[],|r|r.get::<_,String>(0)).unwrap();
        assert_eq!(state(&a),state(&b));
        assert_eq!(merge(&mut a,&changes).unwrap(),0);
        assert_eq!(serde_json::from_str::<Value>(&state(&a)).unwrap()[0]["id"],"b");
        super::super::sync_records::track(&a,"tasks",r#"[{"id":"b","name":"edited"}]"#).unwrap();
        assert_eq!(a.query_row("SELECT version FROM sync_records WHERE record_id='b'",[],|r|r.get::<_,i64>(0)).unwrap(),3);
    }
}
