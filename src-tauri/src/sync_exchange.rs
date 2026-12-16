//! Encrypted exchange; uploads enabled only in isolated test mode.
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
    let key=state.key.ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let bytes=decrypt(&key,&e,PUSH_REQUEST).map_err(|_|StatusCode::UNAUTHORIZED)?;
    let sandbox=state.sandbox.ok_or(StatusCode::FORBIDDEN)?;
    let req:Push=serde_json::from_slice(&bytes).map_err(|_|StatusCode::BAD_REQUEST)?;
    let nonce=e.nonce.to_ascii_lowercase();
    let count=tokio::task::spawn_blocking(move || {
        sandbox.lock().map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?.apply(nonce,&req.changes)
    }).await.map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)??;
    let mut aad=PUSH_RESPONSE.to_vec(); aad.extend_from_slice(e.nonce.as_bytes());
    encrypt(&key,&serde_json::to_vec(&serde_json::json!({"applied":count})).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?,&aad).map(Json).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)
}
#[derive(Deserialize, Serialize)]
pub struct Envelope { nonce: String, ciphertext: String }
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
fn decrypt(key: &[u8;32], e: &Envelope, aad: &[u8]) -> Result<Vec<u8>,()> {
    let n=hex::decode(&e.nonce).map_err(|_| ())?;
    if n.len()!=24 { return Err(()); }
    let ct=hex::decode(&e.ciphertext).map_err(|_| ())?;
    XChaCha20Poly1305::new(key.into()).decrypt(XNonce::from_slice(&n),Payload{msg:&ct,aad}).map_err(|_| ())
}
fn encrypt(key: &[u8;32], bytes: &[u8], aad: &[u8]) -> Result<Envelope,()> {
    let mut n=[0u8;24]; getrandom::getrandom(&mut n).map_err(|_| ())?;
    let ct=XChaCha20Poly1305::new(key.into()).encrypt(XNonce::from_slice(&n),Payload{msg:bytes,aad}).map_err(|_| ())?;
    Ok(Envelope{nonce:hex::encode(n),ciphertext:hex::encode(ct)})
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
    let key=state.key.ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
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
