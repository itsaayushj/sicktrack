//! Manual client transport. Caller owns an isolated database or must suspend UI writes.
use super::{sync_client as client, sync_merge::{self,Change},err};
use rusqlite::Connection;
use serde::{Serialize,Deserialize};
use serde_json::{Value,json};
use chacha20poly1305::{XChaCha20Poly1305,XNonce,KeyInit,aead::{Aead,Payload}};
#[derive(Serialize,Deserialize)]
struct Envelope { nonce:String,ciphertext:String, #[serde(skip_serializing_if="Option::is_none")] device_id:Option<String> }
#[derive(Deserialize)]
struct Entry { revision:i64, change:Change }
#[derive(Deserialize)]
struct Page { entries:Vec<Entry>,next:i64,more:bool }
pub struct Transport(reqwest::Client);
impl Transport {
 pub fn new()->Result<Self,String>{ Ok(Self(reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none()).timeout(std::time::Duration::from_secs(15)).build().map_err(err)?)) }
 pub async fn send(&self,address:&str,kind:&str,data:Value,key:&[u8;32],id:Option<&str>)->Result<Value,String>{
  if !client::address_valid(address){return Err("Invalid private LAN address".into());}
  let mut nonce=[0;24]; getrandom::getrandom(&mut nonce).map_err(err)?;
  let cipher=XChaCha20Poly1305::new(key.into());
  let aad=format!("sicktrack/v1/{kind}/request");
  let bytes=serde_json::to_vec(&data).map_err(err)?;
  let ciphertext=cipher.encrypt(XNonce::from_slice(&nonce),Payload{msg:&bytes,aad:aad.as_bytes()}).map_err(|_|"Encryption failed")?;
  let e=Envelope{nonce:hex::encode(nonce),ciphertext:hex::encode(ciphertext),device_id:id.map(str::to_owned)};
  let response=self.0.post(format!("{address}/sync/v1/{kind}")).header("Content-Type","application/json").body(serde_json::to_vec(&e).map_err(err)?).send().await.map_err(err)?.error_for_status().map_err(err)?;
  let mut response=response; let mut body=Vec::new();
  while let Some(chunk)=response.chunk().await.map_err(err)? { if body.len()+chunk.len()>16*1024*1024{return Err("Response too large".into());} body.extend_from_slice(&chunk); }
  let r:Envelope=serde_json::from_slice(&body).map_err(err)?;
  let n=hex::decode(r.nonce).map_err(err)?; if n.len()!=24{return Err("Invalid response nonce".into());}
  let ct=hex::decode(r.ciphertext).map_err(err)?;
  let aad=format!("sicktrack/v1/{kind}/response{}",e.nonce);
  let plain=cipher.decrypt(XNonce::from_slice(&n),Payload{msg:&ct,aad:aad.as_bytes()}).map_err(|_|"Response authentication failed")?;
  serde_json::from_slice(&plain).map_err(err)
 }
 pub async fn sync(&self,db:&mut Connection)->Result<(),String>{
  self.sync_mode(db,false).await
 }
 pub async fn sync_staged(&self,db:&mut Connection)->Result<(),String>{self.sync_mode(db,true).await}
 async fn sync_mode(&self,db:&mut Connection,staged:bool)->Result<(),String>{
  let s=client::status(db)?.ok_or("Not paired")?; let key=client::credential(db)?.ok_or("Missing credential")?;
  // Upload only local-origin changes; imported records must not echo back.
  let local=super::sync_foundation::identity(db).map_err(err)?.device_id;
  let mut cursor=s.upload_cursor;
  for _ in 0..100 {
   let rows={let mut stmt=db.prepare("SELECT revision,collection,record_id,payload,version,device_id FROM sync_changes WHERE revision>?1 ORDER BY revision LIMIT 100").map_err(err)?;
    let rows=stmt.query_map([cursor],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,Option<String>>(3)?,r.get::<_,i64>(4)?,r.get::<_,String>(5)?))).map_err(err)?.collect::<Result<Vec<_>,_>>().map_err(err)?; rows};
   if rows.is_empty(){break;}
   let next=rows.last().unwrap().0; let mut changes=Vec::new();
   for (_,collection,record_id,payload,version,device_id) in rows {if device_id==local {changes.push(Change{collection,record_id,payload:payload.map(|p|serde_json::from_str(&p)).transpose().map_err(err)?,version,device_id});}}
   if !changes.is_empty(){let ack=self.send(&s.address,"push",json!({"changes":changes}),&key,Some(&s.device_id)).await?; if ack["queued"].as_u64()!=Some(changes.len() as u64){return Err("Unexpected upload acknowledgement".into());}}
   client::advance(db,&s.device_id,true,cursor,next)?; cursor=next;
  }
  let mut cursor=s.download_cursor;
  for _ in 0..100 {
   let page:Page=serde_json::from_value(self.send(&s.address,"pull",json!({"after":cursor}),&key,Some(&s.device_id)).await?).map_err(err)?;
   let mut prev=cursor; for e in &page.entries {if e.revision<=prev{return Err("Invalid revision order".into());} prev=e.revision;}
   if page.entries.len()>100 || page.next!=prev || (page.more && prev==cursor){return Err("Invalid page cursor".into());}
   let changes=page.entries.into_iter().map(|e|e.change).collect::<Vec<_>>();
   let tx=db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(err)?; if !changes.is_empty(){if staged { stage_download(&tx,&s.device_id,cursor,&changes)?; } else {sync_merge::merge_in(&tx,&changes)?;}} client::advance(&tx,&s.device_id,false,cursor,page.next)?; tx.commit().map_err(err)?;
   cursor=page.next; if !page.more{break;}
  }
  client::mark_success(db,&s.device_id)
 }
}

// Persist the downloaded page and cursor in the same transaction. Do not touch
// mounted UI storage until the existing idle checkpoint applies the inbox.
fn stage_download(db:&Connection,id:&str,cursor:i64,changes:&[Change])->Result<(),String>{
 let mut needed=Vec::new();
 for c in changes {
  if !super::sync_records::COLLECTIONS.contains(&c.collection.as_str()) || c.record_id.is_empty() || c.device_id.is_empty() || c.version<=0 || c.version>=i64::MAX-1 || c.payload.as_ref().is_some_and(|p|p.get("id").and_then(Value::as_str)!=Some(c.record_id.as_str())) {return Err("Invalid downloaded record".into());}
  use rusqlite::OptionalExtension;
  let old:Option<(i64,i64,String,Option<String>)>=db.query_row("SELECT version,deleted,device_id,payload FROM sync_records WHERE collection=?1 AND record_id=?2",rusqlite::params![c.collection,c.record_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(err)?;
  if let Some((v,d,origin,payload))=&old {if (c.version,i64::from(c.payload.is_none()),c.device_id.as_str())==(*v,*d,origin.as_str()) && c.payload.as_ref().map(serde_json::to_string).transpose().map_err(err)?.as_ref()!=payload.as_ref() {return Err("Conflicting downloaded version".into());}}
  if old.as_ref().is_none_or(|(v,d,origin,_)|(c.version,i64::from(c.payload.is_none()),c.device_id.as_str())>(*v,*d,origin.as_str())) {needed.push(c);}
 }
 if needed.is_empty(){return Ok(());}
 let pending:i64=db.query_row("SELECT count(*) FROM sync_inbox WHERE applied=0",[],|r|r.get(0)).map_err(err)?;
 if pending>=100{return Err("Apply pending changes before downloading more".into());}
 db.execute("INSERT INTO sync_inbox(nonce,body) VALUES (?1,?2)",rusqlite::params![format!("download:{id}:{cursor}"),serde_json::to_string(&needed).map_err(err)?]).map_err(err)?;
 Ok(())
}

#[cfg(test)]
mod staged_tests {
 use super::*;
 #[test] fn download_cursor_and_inbox_are_atomic(){
  let mut db=Connection::open_in_memory().unwrap();
  db.execute_batch("CREATE TABLE storage(key TEXT PRIMARY KEY,value TEXT NOT NULL); CREATE TABLE sync_inbox(nonce TEXT PRIMARY KEY,body TEXT NOT NULL,applied INTEGER NOT NULL DEFAULT 0);").unwrap();
  super::super::sync_foundation::migrate(&db).unwrap();super::super::sync_records::migrate(&db).unwrap();super::super::sync_merge::migrate(&db).unwrap();client::migrate(&db).unwrap();
  let id="0123456789abcdef0123456789abcdef";client::enroll(&db,"http://192.168.0.1:47831",id,&[7;32]).unwrap();
  let c=Change{collection:"tasks".into(),record_id:"a".into(),payload:Some(serde_json::json!({"id":"a","name":"test"})),version:1,device_id:"remote".into()};
  {let tx=db.transaction().unwrap();stage_download(&tx,id,0,&[c.clone()]).unwrap();client::advance(&tx,id,false,0,1).unwrap();tx.rollback().unwrap();}
  assert_eq!(client::status(&db).unwrap().unwrap().download_cursor,0);
  assert_eq!(db.query_row("SELECT count(*) FROM sync_inbox",[],|r|r.get::<_,i64>(0)).unwrap(),0);
  {let tx=db.transaction().unwrap();stage_download(&tx,id,0,&[c.clone()]).unwrap();client::advance(&tx,id,false,0,1).unwrap();tx.commit().unwrap();}
  assert_eq!(client::status(&db).unwrap().unwrap().download_cursor,1);
  assert_eq!(db.query_row("SELECT count(*) FROM sync_records",[],|r|r.get::<_,i64>(0)).unwrap(),0);
  sync_merge::merge(&mut db,&[c.clone()]).unwrap();stage_download(&db,id,1,&[c]).unwrap();
  assert_eq!(db.query_row("SELECT count(*) FROM sync_inbox",[],|r|r.get::<_,i64>(0)).unwrap(),1);
 }
}
