//! Single invitation, explicit local approval, encrypted credential delivery.
use axum::{extract::State,http::StatusCode,Json};
use serde::Deserialize;
use serde_json::json;
use std::{sync::Mutex,time::{Instant,Duration}};
use tauri::Manager;
use super::{Store,sync_exchange::{Exchange,Envelope,encrypt,decrypt}};
#[derive(Default)]
pub struct Pairing(Mutex<Option<Invite>>);
struct Invite { key:[u8;32], expires:Instant, pending:Option<String>, approved:bool }
impl Invite { fn valid(&self)->bool { Instant::now()<self.expires } }
pub fn create(app:&tauri::AppHandle)->Result<(),String>{
 let mut key=[0;32]; getrandom::getrandom(&mut key).map_err(super::err)?;
 let state=app.state::<Pairing>(); let mut slot=state.0.lock().map_err(super::err)?;
 let dir=app.state::<Store>().dir.clone();
 #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; use std::io::Write;
 let path=dir.join("pairing-invite"); let _=std::fs::remove_file(&path);
 let mut file=std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path).map_err(super::err)?;
 file.write_all(hex::encode(key).as_bytes()).map_err(super::err)?; }
 #[cfg(not(unix))] { return Err("Development pairing is Linux only".into()); }
 *slot=Some(Invite{key,expires:Instant::now()+Duration::from_secs(300),pending:None,approved:false}); Ok(())
}
pub fn approve(app:&tauri::AppHandle)->Result<(),String>{
 let state=app.state::<Pairing>(); let mut slot=state.0.lock().map_err(super::err)?;
 let i=slot.as_mut().filter(|i|i.valid()&&i.pending.is_some()).ok_or("No pending pairing request")?; i.approved=true; Ok(())
}
pub fn reject(app:&tauri::AppHandle){ if let Ok(mut slot)=app.state::<Pairing>().0.lock(){*slot=None; super::sync_settings::remove_invite(&app.state::<Store>().dir);} }
pub fn expire(app:&tauri::AppHandle){ if let Ok(mut slot)=app.state::<Pairing>().0.lock(){if slot.as_ref().is_some_and(|i|!i.valid()){*slot=None; super::sync_settings::remove_invite(&app.state::<Store>().dir);}} }
#[derive(Deserialize)] struct Request { action:String, name:Option<String> }
pub async fn pair(State(state):State<Exchange>,Json(e):Json<Envelope>)->Result<Json<Envelope>,StatusCode>{
 let pairing=state.app.state::<Pairing>(); let mut slot=pairing.0.lock().map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?;
 let i=slot.as_mut().filter(|i|i.valid()).ok_or(StatusCode::UNAUTHORIZED)?;
 let bytes=decrypt(&i.key,&e,b"sicktrack/v1/pair/request").map_err(|_|StatusCode::UNAUTHORIZED)?;
 let req:Request=serde_json::from_slice(&bytes).map_err(|_|StatusCode::BAD_REQUEST)?;
 let mut consumed=false;
 let result=match req.action.as_str(){
 "request"=>{ let name=req.name.unwrap_or_default(); let name=name.trim(); if name.is_empty()||name.chars().count()>80||name.chars().any(char::is_control){return Err(StatusCode::BAD_REQUEST);} if i.pending.is_some(){return Err(StatusCode::CONFLICT);} i.pending=Some(name.into()); let _=std::process::Command::new("notify-send").args(["SICKTRACK pairing request", &format!("Device: {name}. Approve or reject in Sync settings or the tray.")]).spawn(); json!({"status":"pending"}) },
 "claim"=>{ if !i.approved {json!({"status":"pending"})} else { let store=state.app.state::<Store>(); let db=store.db.lock().map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?; let (id,key)=super::sync_devices::enroll(&db,i.pending.as_deref().ok_or(StatusCode::CONFLICT)?).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?; consumed=true; json!({"status":"approved","device_id":id,"key":hex::encode(key)}) } },
 _=>return Err(StatusCode::BAD_REQUEST)
 };
 let mut aad=b"sicktrack/v1/pair/response".to_vec(); aad.extend_from_slice(e.nonce.as_bytes());
 let response=encrypt(&i.key,&serde_json::to_vec(&result).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?,&aad).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?;
 if consumed {*slot=None; let _=std::fs::remove_file(state.app.state::<Store>().dir.join("pairing-invite"));} Ok(Json(response))
}

#[derive(serde::Serialize)]
pub struct PairStatus { remaining: u64, pending: Option<String>, approved: bool, payload: Option<String> }
#[tauri::command]
pub fn sync_pair_status(app:tauri::AppHandle)->Result<PairStatus,String>{
 let address=super::sync_server::pair_address(app.state::<super::sync_server::Server>())?;
 let state=app.state::<Pairing>(); let slot=state.0.lock().map_err(super::err)?;
 if let Some(i)=slot.as_ref().filter(|i|i.valid()) { if let Some(address)=address {
 let payload=if i.pending.is_none(){Some(json!({"service":"SICKTRACK","protocol":1,"address":address,"invite":hex::encode(i.key)}).to_string())}else{None};
 return Ok(PairStatus{remaining:i.expires.saturating_duration_since(Instant::now()).as_secs()+1,pending:i.pending.clone(),approved:i.approved,payload});
 }}
 Ok(PairStatus{remaining:0,pending:None,approved:false,payload:None})
}
#[tauri::command]
pub fn sync_pair_create(app:tauri::AppHandle)->Result<(),String>{
 if super::sync_server::pair_address(app.state::<super::sync_server::Server>())?.is_none(){return Err("Start the LAN server first".into());}
 create(&app)
}
#[tauri::command]
pub fn sync_pair_approve(app:tauri::AppHandle)->Result<(),String>{approve(&app)}
#[tauri::command]
pub fn sync_pair_cancel(app:tauri::AppHandle){reject(&app)}
