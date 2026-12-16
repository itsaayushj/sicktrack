//! Persistent outbound pairing state. No network operations in this stage.
#![allow(dead_code)]
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct ClientStatus {
    pub address: String,
    pub device_id: String,
    pub upload_cursor: i64,
    pub download_cursor: i64,
    pub last_sync: Option<i64>,
}

pub fn migrate(db: &Connection) -> Result<(), String> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS sync_client (
        singleton INTEGER PRIMARY KEY CHECK(singleton=1),
        address TEXT NOT NULL,
        device_id TEXT NOT NULL,
        secret BLOB NOT NULL CHECK(length(secret)=32),
        upload_cursor INTEGER NOT NULL DEFAULT 0 CHECK(upload_cursor>=0),
        download_cursor INTEGER NOT NULL DEFAULT 0 CHECK(download_cursor>=0),
        last_sync INTEGER
    );").map_err(super::err)
}

pub(crate) fn address_valid(address: &str) -> bool {
    address.strip_prefix("http://").and_then(|s|s.parse::<std::net::SocketAddrV4>().ok())
        .is_some_and(|a| a.ip().is_private() && a.port()!=0)
}

// Called only after authenticated pairing. Never silently replace a pairing.
pub fn enroll(db: &Connection, address: &str, id: &str, key: &[u8;32]) -> Result<(), String> {
    if !address_valid(address) || id.len()!=32 || !id.bytes().all(|b|b.is_ascii_hexdigit()) {
        return Err("Invalid LAN address or device ID".into());
    }
    db.execute("INSERT INTO sync_client(singleton,address,device_id,secret) VALUES (1,?1,?2,?3)",params![address,id,&key[..]]).map_err(super::err)?;
    Ok(())
}
pub fn status(db: &Connection) -> Result<Option<ClientStatus>,String> {
    db.query_row("SELECT address,device_id,upload_cursor,download_cursor,last_sync FROM sync_client WHERE singleton=1",[],|r|Ok(ClientStatus{address:r.get(0)?,device_id:r.get(1)?,upload_cursor:r.get(2)?,download_cursor:r.get(3)?,last_sync:r.get(4)?})).optional().map_err(super::err)
}
pub fn credential(db: &Connection) -> Result<Option<[u8;32]>,String> {
    let value:Option<Vec<u8>>=db.query_row("SELECT secret FROM sync_client WHERE singleton=1",[],|r|r.get(0)).optional().map_err(super::err)?;
    value.map(|v|v.try_into().map_err(|_|"Invalid client credential".into())).transpose()
}
// Caller must commit cursor and corresponding durable data changes together.
// Compare-and-set prevents stale workers from overwriting newer progress.
pub fn advance(db:&Connection,id:&str,upload:bool,expected:i64,next:i64)->Result<(),String>{
    if expected<0 || next<expected {return Err("Invalid cursor transition".into());}
    let sql=if upload {"UPDATE sync_client SET upload_cursor=?1 WHERE singleton=1 AND device_id=?2 AND upload_cursor=?3"} else {"UPDATE sync_client SET download_cursor=?1 WHERE singleton=1 AND device_id=?2 AND download_cursor=?3"};
    if db.execute(sql,params![next,id,expected]).map_err(super::err)?!=1 {return Err("Stale sync cursor or pairing".into());}
    Ok(())
}
pub fn mark_success(db:&Connection,id:&str)->Result<(),String>{
    if db.execute("UPDATE sync_client SET last_sync=unixepoch() WHERE singleton=1 AND device_id=?1",[id]).map_err(super::err)?!=1{return Err("Pairing changed".into());} Ok(())
}
pub fn forget(db:&Connection)->Result<(),String>{
    db.execute("DELETE FROM sync_client WHERE singleton=1",[]).map_err(super::err)?; Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID:&str="0123456789abcdef0123456789abcdef";
    #[test]
    fn client_persistence_and_migration(){
        let db=Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE storage(key TEXT PRIMARY KEY,value TEXT); INSERT INTO storage VALUES ('sessions','[]');").unwrap();
        migrate(&db).unwrap(); assert!(status(&db).unwrap().is_none());
        assert!(enroll(&db,"http://8.8.8.8:47831",ID,&[7;32]).is_err());
        enroll(&db,"http://192.168.0.105:47831",ID,&[7;32]).unwrap();
        assert!(enroll(&db,"http://192.168.0.105:47831",ID,&[8;32]).is_err());
        advance(&db,ID,true,0,12).unwrap(); mark_success(&db,ID).unwrap();
        migrate(&db).unwrap(); let s=status(&db).unwrap().unwrap();
        assert_eq!(s.upload_cursor,12); assert_eq!(s.download_cursor,0); assert!(s.last_sync.is_some());
        assert_eq!(credential(&db).unwrap(),Some([7;32]));
        assert!(!serde_json::to_string(&s).unwrap().contains("secret"));
        forget(&db).unwrap(); assert!(credential(&db).unwrap().is_none());
        assert_eq!(db.query_row("SELECT value FROM storage WHERE key='sessions'",[],|r|r.get::<_,String>(0)).unwrap(),"[]");
    }
    #[test]
    fn client_cursor_atomicity(){
        let mut db=Connection::open_in_memory().unwrap(); migrate(&db).unwrap();
        enroll(&db,"http://192.168.0.105:47831",ID,&[7;32]).unwrap();
        {let tx=db.transaction().unwrap(); advance(&tx,ID,false,0,100).unwrap(); tx.rollback().unwrap();}
        assert_eq!(status(&db).unwrap().unwrap().download_cursor,0);
        advance(&db,ID,false,0,100).unwrap();
        assert!(advance(&db,ID,false,0,200).is_err()); assert!(advance(&db,ID,false,100,99).is_err());
        assert!(advance(&db,"wrong",true,0,1).is_err());
        assert_eq!(status(&db).unwrap().unwrap().upload_cursor,0);
    }
}
