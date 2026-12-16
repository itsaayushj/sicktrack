//! Local trusted-device registry. No network enrollment in this stage.
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Device { pub id: String, pub name: String, pub created_at: i64, pub revoked: bool }

pub fn migrate(db: &Connection) -> Result<(), String> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS sync_devices(id TEXT PRIMARY KEY, name TEXT NOT NULL, secret BLOB NOT NULL CHECK(length(secret)=32), created_at INTEGER NOT NULL, revoked INTEGER NOT NULL DEFAULT 0 CHECK(revoked IN (0,1))); ").map_err(super::err)
}
// Enrollment is intentionally local-only until desktop approval is implemented.
#[allow(dead_code)]
pub fn enroll(db: &Connection, name: &str) -> Result<(String, [u8;32]), String> {
    let name=name.trim();
    if name.is_empty() || name.chars().count()>80 || name.chars().any(char::is_control) { return Err("Invalid device name".into()); }
    let mut id=[0u8;16]; let mut secret=[0u8;32];
    getrandom::getrandom(&mut id).map_err(super::err)?;
    getrandom::getrandom(&mut secret).map_err(super::err)?;
    let id=hex::encode(id);
    db.execute("INSERT INTO sync_devices(id,name,secret,created_at) VALUES (?1,?2,?3,unixepoch())",params![id,name,&secret[..]]).map_err(super::err)?;
    Ok((id,secret))
}
#[allow(dead_code)]
pub fn credential(db: &Connection, id: &str) -> Result<Option<[u8;32]>,String> {
    let value:Option<Vec<u8>>=db.query_row("SELECT secret FROM sync_devices WHERE id=?1 AND revoked=0",[id],|r|r.get(0)).optional().map_err(super::err)?;
    value.map(|v|v.try_into().map_err(|_|"Invalid stored credential".to_string())).transpose()
}
pub fn list(db: &Connection) -> Result<Vec<Device>,String> {
    let mut stmt=db.prepare("SELECT id,name,created_at,revoked FROM sync_devices ORDER BY created_at,id").map_err(super::err)?;
    let rows=stmt.query_map([],|r|Ok(Device{id:r.get(0)?,name:r.get(1)?,created_at:r.get(2)?,revoked:r.get(3)?})).map_err(super::err)?;
    rows.collect::<Result<Vec<_>,_>>().map_err(super::err)
}
pub fn revoke(db: &Connection,id:&str)->Result<bool,String>{
    // Erase the old key from the logical row; SQLite backups/WAL may retain it.
    db.execute("UPDATE sync_devices SET revoked=1,secret=zeroblob(32) WHERE id=?1 AND revoked=0",[id]).map(|n|n==1).map_err(super::err)
}
#[tauri::command]
pub fn sync_devices_list(store:tauri::State<super::Store>)->Result<Vec<Device>,String>{
    let db=store.db.lock().map_err(super::err)?; list(&db)
}
#[tauri::command]
pub fn sync_device_revoke(store:tauri::State<super::Store>,id:String)->Result<bool,String>{
    let db=store.db.lock().map_err(super::err)?; revoke(&db,&id)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn registry_lifecycle(){
        let db=Connection::open_in_memory().unwrap(); migrate(&db).unwrap(); migrate(&db).unwrap();
        assert!(enroll(&db," ").is_err());
        let (a,ka)=enroll(&db,"Phone").unwrap(); let (b,kb)=enroll(&db,"Tablet").unwrap();
        assert_ne!(a,b); assert_ne!(ka,kb); assert_eq!(credential(&db,&a).unwrap(),Some(ka));
        assert_eq!(list(&db).unwrap().len(),2); assert!(revoke(&db,&a).unwrap()); assert!(!revoke(&db,&a).unwrap());
        assert_eq!(credential(&db,&a).unwrap(),None); assert_eq!(credential(&db,&b).unwrap(),Some(kb));
        let serialized=serde_json::to_string(&list(&db).unwrap()).unwrap(); assert!(!serialized.contains("secret"));
    }
}
