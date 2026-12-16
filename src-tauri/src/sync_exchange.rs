//! Read-only encrypted exchange. Incoming writes intentionally deferred.
use axum::{extract::State, http::StatusCode, Json};
use chacha20poly1305::{XChaCha20Poly1305, XNonce, KeyInit, aead::{Aead, Payload}};
use serde::{Deserialize, Serialize};
use tauri::Manager;
use super::{Store, sync_merge::Change};

#[derive(Clone)]
pub struct Exchange { pub app: tauri::AppHandle, pub key: Option<[u8;32]> }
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
    let result=tokio::task::spawn_blocking(move || {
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
