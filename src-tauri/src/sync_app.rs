//! Desktop client: one native worker, short SQLite transactions, staged downloads.
use super::{Store,err,sync_client as client,sync_transport::Transport};
use std::{sync::{Mutex,atomic::{AtomicBool,Ordering}},time::{Duration,Instant}};
use tauri::{Manager,State};
use serde::{Deserialize,Serialize};
use serde_json::json;
#[derive(Default)]
pub struct Runtime { busy:AtomicBool, requested:AtomicBool, message:Mutex<String>, invitation:Mutex<Option<Invitation>> }
pub(crate) struct Guard<'a>(&'a AtomicBool);
impl Drop for Guard<'_>{fn drop(&mut self){self.0.store(false,Ordering::Release);}}
impl Runtime {pub(crate) fn has_invitation(&self)->Result<bool,String>{Ok(self.invitation.lock().map_err(err)?.as_ref().is_some_and(|i|Instant::now()<i.expires))} pub(crate) fn lock(&self)->Result<Guard<'_>,String>{self.busy.compare_exchange(false,true,Ordering::AcqRel,Ordering::Acquire).map_err(|_|"Sync operation already running".to_string())?;Ok(Guard(&self.busy))} fn message(&self,s:String){if let Ok(mut m)=self.message.lock(){*m=s;}}}
#[derive(Clone)] struct Invitation{address:String,key:[u8;32],expires:Instant}
#[derive(Deserialize)] struct Code{service:String,protocol:u32,address:String,invite:String}
#[derive(Serialize)] pub struct View{pairing:Option<client::ClientStatus>,auto:bool,busy:bool,message:String,awaiting_approval:bool}
fn automatic(db:&rusqlite::Connection)->Result<bool,String>{db.query_row("SELECT EXISTS(SELECT 1 FROM metadata WHERE key='client-auto')",[],|r|r.get(0)).map_err(err)}
#[tauri::command] pub fn client_status(store:State<Store>,runtime:State<Runtime>)->Result<View,String>{let db=store.db.lock().map_err(err)?;Ok(View{pairing:client::status(&db)?,auto:automatic(&db)?,busy:runtime.busy.load(Ordering::Acquire),message:runtime.message.lock().map_err(err)?.clone(),awaiting_approval:runtime.invitation.lock().map_err(err)?.as_ref().is_some_and(|i|Instant::now()<i.expires)})}
#[tauri::command] pub async fn client_pair_request(app:tauri::AppHandle,code:String,name:String)->Result<(),String>{
 let runtime=app.state::<Runtime>();let _guard=runtime.lock()?;
 let c:Code=serde_json::from_str(&code).map_err(|_|"Invalid pairing code")?;
 if c.service!="SICKTRACK"||c.protocol!=1||!client::address_valid(&c.address){return Err("Invalid LAN pairing code".into());}
 if name.trim().is_empty()||name.chars().count()>80||name.chars().any(char::is_control){return Err("Enter a valid device name".into());}
 if super::sync_server::pair_address(app.state())?.is_some(){return Err("Stop your local server before joining a host".into());}
 {let store=app.state::<Store>();let db=store.db.lock().map_err(err)?;if client::status(&db)?.is_some(){return Err("Unpair first".into());}}
 let key:[u8;32]=hex::decode(c.invite).map_err(err)?.try_into().map_err(|_|"Invalid invitation key")?;
 let response=Transport::new()?.send(&c.address,"pair",json!({"action":"request","name":name.trim()}),&key,None).await?;
 if response["status"]!="pending"{return Err("Unexpected pairing response".into());}
 *runtime.invitation.lock().map_err(err)?=Some(Invitation{address:c.address,key,expires:Instant::now()+Duration::from_secs(300)});Ok(())
}
#[tauri::command] pub async fn client_pair_claim(app:tauri::AppHandle)->Result<bool,String>{
 let runtime=app.state::<Runtime>();let _guard=runtime.lock()?;
 if super::sync_server::pair_address(app.state())?.is_some(){return Err("Stop your local server before claiming pairing".into());}
 let invite=runtime.invitation.lock().map_err(err)?.clone().filter(|i|Instant::now()<i.expires).ok_or("Invitation expired; create a new code")?;
 let r=Transport::new()?.send(&invite.address,"pair",json!({"action":"claim"}),&invite.key,None).await?;
 if r["status"]=="pending"{return Ok(false);} if r["status"]!="approved"{return Err("Unexpected pairing response".into());}
 let id=r["device_id"].as_str().ok_or("Missing device ID")?;let key:[u8;32]=hex::decode(r["key"].as_str().ok_or("Missing key")?).map_err(err)?.try_into().map_err(|_|"Invalid key")?;
 {let store=app.state::<Store>();let mut db=store.db.lock().map_err(err)?;let tx=db.transaction().map_err(err)?;client::enroll(&tx,&invite.address,id,&key)?;tx.execute("INSERT OR IGNORE INTO metadata VALUES ('client-auto')",[]).map_err(err)?;tx.commit().map_err(err)?;}
 *runtime.invitation.lock().map_err(err)?=None;runtime.requested.store(true,Ordering::Release);Ok(true)
}
#[tauri::command] pub fn client_pair_cancel(runtime:State<Runtime>)->Result<(),String>{let _guard=runtime.lock()?;*runtime.invitation.lock().map_err(err)?=None;Ok(())}
#[tauri::command] pub fn client_forget(store:State<Store>,runtime:State<Runtime>)->Result<(),String>{let _guard=runtime.lock()?;let mut db=store.db.lock().map_err(err)?;let tx=db.transaction().map_err(err)?;client::forget(&tx)?;tx.execute("DELETE FROM metadata WHERE key='client-auto'",[]).map_err(err)?;tx.commit().map_err(err)?;runtime.requested.store(false,Ordering::Release);runtime.message(String::new());Ok(())}
#[tauri::command] pub fn client_auto(store:State<Store>,runtime:State<Runtime>,enabled:bool)->Result<(),String>{let db=store.db.lock().map_err(err)?;if client::status(&db)?.is_none(){return Err("Not paired".into());}if enabled{db.execute("INSERT OR IGNORE INTO metadata VALUES ('client-auto')",[]).map_err(err)?;runtime.requested.store(true,Ordering::Release);}else{db.execute("DELETE FROM metadata WHERE key='client-auto'",[]).map_err(err)?;}Ok(())}
#[tauri::command] pub fn client_now(store:State<Store>,runtime:State<Runtime>)->Result<(),String>{let db=store.db.lock().map_err(err)?;if client::status(&db)?.is_none(){return Err("Not paired".into());}runtime.requested.store(true,Ordering::Release);Ok(())}
pub fn start(app:tauri::AppHandle){tauri::async_runtime::spawn(async move{
 let mut next=Instant::now();let mut failures=0u32;
 loop{tokio::time::sleep(Duration::from_secs(1)).await;
 let runtime=app.state::<Runtime>();
 let ready={let store=app.state::<Store>();let result=store.db.lock().map_err(err).and_then(|db|Ok((client::status(&db)?.is_some(),automatic(&db)?)));result};
 let Ok((paired,auto))=ready else{continue;};if !paired{failures=0;next=Instant::now();continue;}
 if !runtime.requested.load(Ordering::Acquire)&&(!auto||Instant::now()<next){continue;}
 let Ok(_guard)=runtime.lock() else{continue;};runtime.requested.store(false,Ordering::Release);runtime.message("Synchronizing…".into());
 let path=app.state::<Store>().dir.join("sicktrack.db");
 // Connection is owned by this worker; no shared Store mutex held over network I/O.
 let result=async{let mut db=rusqlite::Connection::open(path).map_err(err)?;db.busy_timeout(Duration::from_secs(5)).map_err(err)?;db.execute_batch("PRAGMA synchronous=FULL;").map_err(err)?;Transport::new()?.sync_staged(&mut db).await}.await;
 match result{Ok(())=>{failures=0;next=Instant::now()+Duration::from_secs(30);runtime.message("Connected; incoming changes may await application".into());},Err(e)=>{failures=failures.saturating_add(1);let delay=(5u64<<failures.saturating_sub(1).min(6)).min(300);next=Instant::now()+Duration::from_secs(delay);runtime.message(format!("Sync failed: {e}. Automatic retry in {delay}s (if enabled)."));}}
 }
});}
