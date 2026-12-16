use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;
use std::collections::BTreeMap;

pub const KEYS: [&str; 9] = ["tasks", "sessions", "break-history-v5", "long-goals", "subjects", "archived-subjects", "subject-custom-colors", "goals", "progression-v1"];
pub const COLLECTIONS: [&str; 10] = ["tasks", "sessions", "break-history-v5", "long-goals", "subjects", "archived-subjects", "subject-custom-colors", "goals", "progression-v1", "milestone-events"];
fn array_records(key: &str) -> bool { matches!(key,"tasks"|"sessions"|"break-history-v5"|"long-goals") }
fn wrap(id: &str, value: Value) -> Value { serde_json::json!({"id":id,"value":value}) }
fn encode(key: &str, raw: &str) -> Result<Vec<Value>,String> {
    let v: Value=serde_json::from_str(raw).map_err(super::err)?;
    if array_records(key) { return serde_json::from_value(v).map_err(super::err); }
    let mut out=Vec::new();
    match key {
        "subjects"|"archived-subjects" => for x in v.as_array().ok_or("Expected subject list")? { out.push(wrap(x.as_str().ok_or("Expected subject name")?,x.clone())); },
        "goals" => for (i,x) in v.as_array().ok_or("Expected goals list")?.iter().enumerate() { out.push(wrap(&i.to_string(),x.clone())); },
        "subject-custom-colors" => for (k,x) in v.as_object().ok_or("Expected colors map")? { out.push(wrap(k,x.clone())); },
        "progression-v1" => {
            let obj=v.as_object().ok_or("Expected profile")?;
            for (k,x) in obj {
                match k.as_str() {
                    "rewards" => for (id,r) in x.as_object().ok_or("Expected rewards")? { out.push(wrap(&format!("reward:{id}"),r.clone())); },
                    "owned"|"freezes" => for item in x.as_array().ok_or("Expected profile list")? { out.push(wrap(&format!("{k}:{}",item.as_str().ok_or("Expected string")?),item.clone())); },
                    "freezeBought" => {},
                    _ => out.push(wrap(&format!("setting:{k}"),x.clone())),
                }
            }
        },
        _ => return Err("Unknown collection".into()),
    }
    Ok(out)
}
pub fn decode(key:&str, rows:Vec<Value>) -> Result<Value,String> {
    if array_records(key) { return Ok(Value::Array(rows)); }
    let mut map=serde_json::Map::new();
    for row in rows { let id=row["id"].as_str().ok_or("Missing ID")?.to_owned(); map.insert(id,row["value"].clone()); }
    Ok(match key {
        "subjects"|"archived-subjects" => Value::Array(map.into_values().collect()),
        "goals" => { let mut values=vec![]; for (i,default) in [35,140].iter().enumerate() { values.push(map.remove(&i.to_string()).unwrap_or(serde_json::json!(default))); } Value::Array(values) },
        "subject-custom-colors" => Value::Object(map),
        "progression-v1" => {
            let mut profile=serde_json::json!({"rewards":{},"owned":[],"freezes":[],"pet":"🐧","name":"Pip","equipped":"","enabled":true});
            for (id,v) in map { if let Some(k)=id.strip_prefix("reward:") { profile["rewards"][k]=v; } else if id.starts_with("owned:") { profile["owned"].as_array_mut().unwrap().push(v); } else if id.starts_with("freezes:") { profile["freezes"].as_array_mut().unwrap().push(v); } else if let Some(k)=id.strip_prefix("setting:") { profile[k]=v; } }
            profile["freezeBought"]=serde_json::json!(profile["freezes"].as_array().unwrap().len()); profile
        },
        _ => return Err("Unknown collection".into()),
    })
}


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
    let mut rows = encode(key,raw)?;
    if key == "long-goals" {
        let mut events=Vec::new();
        for row in &mut rows { let id=row["id"].as_str().ok_or("Missing milestone ID")?.to_owned(); if let Some(es)=row.as_object_mut().and_then(|o|o.remove("events")) { for e in es.as_array().ok_or("Invalid events")? { let eid=e["id"].as_str().ok_or("Missing event ID")?; events.push(serde_json::json!({"id":format!("{id}:{eid}"),"goal":id,"event":e})); } } }
        track_rows(db,"milestone-events",events)?;
    }
    track_rows(db,key,rows)
}
fn track_rows(db:&Connection,key:&str,rows:Vec<Value>)->Result<(),String> {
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
        let raw: Option<String> = db.query_row("SELECT value FROM storage WHERE key=?1",[key],|r|r.get(0)).optional().map_err(super::err)?;
        let Some(raw)=raw else { track_rows(db,key,vec![])?; if key=="long-goals" {track_rows(db,"milestone-events",vec![])?;} continue; };
        let normalized = if array_records(key) {normalize(db,&raw)?} else {raw.clone()};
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
