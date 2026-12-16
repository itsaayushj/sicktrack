//! Encrypted exchange; live uploads are staged until explicitly applied.
use axum::{extract::State, http::StatusCode, Json};
use chacha20poly1305::{XChaCha20Poly1305, XNonce, KeyInit, aead::{Aead, Payload}};
use serde::{Deserialize, Serialize};
use tauri::Manager;
use super::{Store, sync_merge::Change};

#[derive(Clone)]
pub struct Exchange { pub app: tauri::AppHandle, pub key: Option<[u8;32]>, pub sandbox: Option<std::sync::Arc<std::sync::Mutex<Sandbox>>> }
pub struct Sandbox { db: rusqlite::Connection, nonces: std::collections::HashSet<String> }
impl Sandbox {
    pub fn new() -> Result<Self,String> {
        let db=rusqlite::Connection::open_in_memory().map_err(super::err)?;
        db.execute_batch("CREATE TABLE storage(key TEXT PRIMARY KEY,value TEXT NOT NULL)").map_err(super::err)?;
        super::sync_foundation::migrate(&db).map_err(super::err)?;
        super::sync_records::migrate(&db)?;
        super::sync_merge::migrate(&db)?;
        Ok(Self{db,nonces:Default::default()})
    }
    fn apply(&mut self, nonce:String, changes:&[Change]) -> Result<usize,StatusCode> {
        if changes.is_empty() || changes.len()>100 {return Err(StatusCode::BAD_REQUEST);}
        if self.nonces.contains(&nonce) {return Err(StatusCode::CONFLICT);}
        if self.nonces.len()>=10000 {return Err(StatusCode::SERVICE_UNAVAILABLE);}
        let count=super::sync_merge::merge(&mut self.db,changes).map_err(|_|StatusCode::BAD_REQUEST)?;
        self.nonces.insert(nonce);
        Ok(count)
    }
}
const PUSH_REQUEST: &[u8]=b"sicktrack/v1/push/request";
const PUSH_RESPONSE: &[u8]=b"sicktrack/v1/push/response";
#[derive(Deserialize)]
struct Push { changes: Vec<Change> }
pub async fn push(State(state):State<Exchange>, Json(e):Json<Envelope>) -> Result<Json<Envelope>,StatusCode> {
    let key=request_key(&state,&e)?;
    let bytes=decrypt(&key,&e,PUSH_REQUEST).map_err(|_|StatusCode::UNAUTHORIZED)?;
    let sandbox=state.sandbox;
    let app=state.app;
    let req:Push=serde_json::from_slice(&bytes).map_err(|_|StatusCode::BAD_REQUEST)?;
    let nonce=e.nonce.to_ascii_lowercase();
    let e_dev_only=e.device_id.is_none();
    let authenticated_id=e.device_id.clone();
    let result=tokio::task::spawn_blocking(move || {
        if let Some(sandbox)=sandbox {
            let count=sandbox.lock().map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?.apply(nonce,&req.changes)?;
            return Ok(serde_json::json!({"applied":count}));
        }
        if e_dev_only && std::env::var("SICKTRACK_SYNC_LIVE").as_deref()!=Ok("1") {return Err(StatusCode::FORBIDDEN);}
        let store=app.state::<Store>();
        let mut db=store.db.lock().map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?;
        if let Some(id)=authenticated_id.as_deref(){if super::sync_devices::credential(&db,id).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?!=Some(key){return Err(StatusCode::UNAUTHORIZED);}}
        stage(&mut db,&nonce,&req.changes)?;
        Ok(serde_json::json!({"queued":req.changes.len(),"applied":0}))
    }).await.map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)??;
    let mut aad=PUSH_RESPONSE.to_vec(); aad.extend_from_slice(e.nonce.as_bytes());
    encrypt(&key,&serde_json::to_vec(&result).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?,&aad).map(Json).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)
}
#[derive(Deserialize, Serialize)]
pub struct Envelope { pub nonce: String, pub ciphertext: String, #[serde(default, skip_serializing_if="Option::is_none")] pub device_id: Option<String> }
#[derive(Deserialize)]
struct Pull { after: i64 }
#[derive(Serialize)]
struct Entry { revision: i64, change: Change }
#[derive(Serialize)]
struct Page { entries: Vec<Entry>, next: i64, more: bool }
const REQUEST: &[u8] = b"sicktrack/v1/pull/request";
const RESPONSE: &[u8] = b"sicktrack/v1/pull/response";

pub fn key() -> Result<Option<[u8;32]>,String> {
    match std::env::var("SICKTRACK_SYNC_KEY") {
        Ok(s) => { let bytes=hex::decode(s).map_err(super::err)?; Ok(Some(bytes.try_into().map_err(|_| "Expected a 32-byte hex sync key".to_string())?)) },
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(e) => Err(super::err(e)),
    }
}
pub(crate) fn decrypt(key: &[u8;32], e: &Envelope, aad: &[u8]) -> Result<Vec<u8>,()> {
    let n=hex::decode(&e.nonce).map_err(|_| ())?;
    if n.len()!=24 { return Err(()); }
    let ct=hex::decode(&e.ciphertext).map_err(|_| ())?;
    XChaCha20Poly1305::new(key.into()).decrypt(XNonce::from_slice(&n),Payload{msg:&ct,aad}).map_err(|_| ())
}
pub(crate) fn encrypt(key: &[u8;32], bytes: &[u8], aad: &[u8]) -> Result<Envelope,()> {
    let mut n=[0u8;24]; getrandom::getrandom(&mut n).map_err(|_| ())?;
    let ct=XChaCha20Poly1305::new(key.into()).encrypt(XNonce::from_slice(&n),Payload{msg:bytes,aad}).map_err(|_| ())?;
    Ok(Envelope{nonce:hex::encode(n),ciphertext:hex::encode(ct),device_id:None})
}
fn page(db: &rusqlite::Connection, after:i64) -> Result<Page,String> {
    let mut stmt=db.prepare("SELECT revision,collection,record_id,payload,version,device_id FROM sync_changes WHERE revision>?1 ORDER BY revision LIMIT 101").map_err(super::err)?;
    let mut rows=stmt.query([after]).map_err(super::err)?;
    let mut entries=Vec::new(); let mut next=after; let mut more=false;
    while let Some(r)=rows.next().map_err(super::err)? {
        if entries.len()==100 {more=true;break;}
        let raw:Option<String>=r.get(3).map_err(super::err)?;
        let payload=raw.map(|s|serde_json::from_str(&s)).transpose().map_err(super::err)?;
        next=r.get(0).map_err(super::err)?;
        entries.push(Entry{revision:next,change:Change{collection:r.get(1).map_err(super::err)?,record_id:r.get(2).map_err(super::err)?,payload,version:r.get(4).map_err(super::err)?,device_id:r.get(5).map_err(super::err)?}});
    }
    Ok(Page{entries,next,more})
}
pub async fn pull(State(state):State<Exchange>, Json(e):Json<Envelope>) -> Result<Json<Envelope>,StatusCode> {
    let key=request_key(&state,&e)?;
    let bytes=decrypt(&key,&e,REQUEST).map_err(|_| StatusCode::UNAUTHORIZED)?;
    let req:Pull=serde_json::from_slice(&bytes).map_err(|_| StatusCode::BAD_REQUEST)?;
    if req.after<0 {return Err(StatusCode::BAD_REQUEST);}
    let app=state.app.clone();
    let sandbox=state.sandbox.clone();
    let result=tokio::task::spawn_blocking(move || {
        if let Some(sandbox)=sandbox { return page(&sandbox.lock().map_err(super::err)?.db,req.after); }
        let store=app.state::<Store>(); let db=store.db.lock().map_err(super::err)?;
        page(&db,req.after)
    }).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let bytes=serde_json::to_vec(&result).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    // Bind response to the authenticated request nonce to prevent response substitution.
    let mut aad=RESPONSE.to_vec(); aad.extend_from_slice(e.nonce.as_bytes());
    encrypt(&key,&bytes,&aad).map(Json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn sandbox_upload() {
        let mut s=Sandbox::new().unwrap();
        let c=Change{collection:"tasks".into(),record_id:"a".into(),payload:Some(serde_json::json!({"id":"a","name":"test"})),version:1,device_id:"test".into()};
        assert_eq!(s.apply("1".into(),&[c.clone()]).unwrap(),1);
        assert_eq!(s.apply("1".into(),&[c.clone()]),Err(StatusCode::CONFLICT));
        assert_eq!(s.apply("2".into(),&[c.clone()]).unwrap(),0);
        let mut invalid=c.clone(); invalid.record_id="bad".into();
        let mut newer=c.clone(); newer.version=2;
        assert!(s.apply("3".into(),&[newer,invalid]).is_err());
        assert_eq!(page(&s.db,0).unwrap().entries.len(),1);
        let mut deleted=c; deleted.version=2; deleted.payload=None;
        assert_eq!(s.apply("4".into(),&[deleted]).unwrap(),1);
        assert!(page(&s.db,1).unwrap().entries[0].change.payload.is_none());
    }
    #[test] fn authenticated_envelope() {
        let k=[7;32]; let mut e=encrypt(&k,b"hello",REQUEST).unwrap();
        assert_eq!(decrypt(&k,&e,REQUEST).unwrap(),b"hello");
        assert!(decrypt(&[8;32],&e,REQUEST).is_err());
        assert!(decrypt(&k,&e,RESPONSE).is_err());
        e.ciphertext.replace_range(0..2,"ff");
        // Guaranteed mutation even if the original byte happened to be ff.
        e.ciphertext.push_str("00");
        assert!(decrypt(&k,&e,REQUEST).is_err());
    }
}

pub fn init_inbox(db:&rusqlite::Connection)->Result<(),String>{
    db.execute_batch("CREATE TABLE IF NOT EXISTS sync_inbox(nonce TEXT PRIMARY KEY, body TEXT NOT NULL, applied INTEGER NOT NULL DEFAULT 0);").map_err(super::err)
}
fn stage(db:&mut rusqlite::Connection,nonce:&str,changes:&[Change])->Result<(),StatusCode>{
    if changes.is_empty() || changes.len()>100 {return Err(StatusCode::BAD_REQUEST);}
    for c in changes {
        if !super::sync_records::COLLECTIONS.contains(&c.collection.as_str()) || c.record_id.is_empty() || c.device_id.is_empty() || c.version<=0 || c.version>=i64::MAX-1 || c.payload.as_ref().is_some_and(|p|p.get("id").and_then(serde_json::Value::as_str)!=Some(c.record_id.as_str())) {return Err(StatusCode::BAD_REQUEST);}
    }
    let tx=db.transaction().map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?;
    let exists:i64=tx.query_row("SELECT count(*) FROM sync_inbox WHERE nonce=?1",[nonce],|r|r.get(0)).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?;
    if exists>0 {return Err(StatusCode::CONFLICT);}
    let pending:i64=tx.query_row("SELECT count(*) FROM sync_inbox WHERE applied=0",[],|r|r.get(0)).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?;
    if pending>=100 {return Err(StatusCode::SERVICE_UNAVAILABLE);}
    let body=serde_json::to_string(changes).map_err(|_|StatusCode::BAD_REQUEST)?;
    tx.execute("INSERT INTO sync_inbox(nonce,body) VALUES (?1,?2)",rusqlite::params![nonce,body]).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?;
    tx.commit().map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)
}
fn apply_inbox(db:&mut rusqlite::Connection)->Result<usize,String>{
    let tx=db.transaction().map_err(super::err)?;
    let bodies={let mut stmt=tx.prepare("SELECT body FROM sync_inbox WHERE applied=0 ORDER BY rowid").map_err(super::err)?; let rows=stmt.query_map([],|r|r.get::<_,String>(0)).map_err(super::err)?.collect::<Result<Vec<_>,_>>().map_err(super::err)?; rows};
    if bodies.is_empty(){return Ok(0);}
    let mut changes=Vec::new();
    for body in bodies {changes.extend(serde_json::from_str::<Vec<Change>>(&body).map_err(super::err)?);}
    let count=super::sync_merge::merge_in(&tx,&changes)?;
    tx.execute("UPDATE sync_inbox SET applied=1,body='' WHERE applied=0",[]).map_err(super::err)?;
    tx.commit().map_err(super::err)?;
    Ok(count)
}
#[tauri::command]
pub fn sync_apply_pending(store:tauri::State<Store>)->Result<usize,String>{
    if std::env::var("SICKTRACK_SYNC_SANDBOX").as_deref()==Ok("1") {return Err("Live sync test mode is not enabled".into());}
    let mut db=store.db.lock().map_err(super::err)?;
    super::backup(&store,&db,true)?;
    apply_inbox(&mut db)
}
#[cfg(test)]
#[test]
fn staged_live_upload(){
    let mut s=Sandbox::new().unwrap(); init_inbox(&s.db).unwrap();
    let c=Change{collection:"tasks".into(),record_id:"a".into(),payload:Some(serde_json::json!({"id":"a","name":"test"})),version:1,device_id:"test".into()};
    stage(&mut s.db,"nonce",&[c.clone()]).unwrap();
    assert_eq!(page(&s.db,0).unwrap().entries.len(),0);
    assert_eq!(apply_inbox(&mut s.db).unwrap(),1);
    assert_eq!(page(&s.db,0).unwrap().entries.len(),1);
    assert_eq!(stage(&mut s.db,"nonce",&[c]),Err(StatusCode::CONFLICT));
    assert_eq!(apply_inbox(&mut s.db).unwrap(),0);
}

fn request_key(state:&Exchange,e:&Envelope)->Result<[u8;32],StatusCode>{
 if let Some(id)=&e.device_id { if state.sandbox.is_some(){return Err(StatusCode::FORBIDDEN);} let store=state.app.state::<Store>(); let db=store.db.lock().map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?; return super::sync_devices::credential(&db,id).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?.ok_or(StatusCode::UNAUTHORIZED); }
 state.key.ok_or(StatusCode::UNAUTHORIZED)
}
