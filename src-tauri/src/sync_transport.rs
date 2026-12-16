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
  let s=client::status(db)?.ok_or("Not paired")?; let key=client::credential(db)?.ok_or("Missing credential")?;
  // Upload only local-origin changes; imported records must not echo back.
  let local=super::sync_foundation::identity(db).map_err(err)?.device_id;
  let mut cursor=s.upload_cursor;
  loop {
   let rows={let mut stmt=db.prepare("SELECT revision,collection,record_id,payload,version,device_id FROM sync_changes WHERE revision>?1 ORDER BY revision LIMIT 100").map_err(err)?;
    let rows=stmt.query_map([cursor],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,Option<String>>(3)?,r.get::<_,i64>(4)?,r.get::<_,String>(5)?))).map_err(err)?.collect::<Result<Vec<_>,_>>().map_err(err)?; rows};
   if rows.is_empty(){break;}
   let next=rows.last().unwrap().0; let mut changes=Vec::new();
   for (_,collection,record_id,payload,version,device_id) in rows {if device_id==local {changes.push(Change{collection,record_id,payload:payload.map(|p|serde_json::from_str(&p)).transpose().map_err(err)?,version,device_id});}}
   if !changes.is_empty(){let ack=self.send(&s.address,"push",json!({"changes":changes}),&key,Some(&s.device_id)).await?; if ack["queued"].as_u64()!=Some(changes.len() as u64){return Err("Unexpected upload acknowledgement".into());}}
   client::advance(db,&s.device_id,true,cursor,next)?; cursor=next;
  }
  let mut cursor=s.download_cursor;
  loop {
   let page:Page=serde_json::from_value(self.send(&s.address,"pull",json!({"after":cursor}),&key,Some(&s.device_id)).await?).map_err(err)?;
   let mut prev=cursor; for e in &page.entries {if e.revision<=prev{return Err("Invalid revision order".into());} prev=e.revision;}
   if page.entries.len()>100 || page.next!=prev || (page.more && prev==cursor){return Err("Invalid page cursor".into());}
   let changes=page.entries.into_iter().map(|e|e.change).collect::<Vec<_>>();
   let tx=db.transaction().map_err(err)?; if !changes.is_empty(){sync_merge::merge_in(&tx,&changes)?;} client::advance(&tx,&s.device_id,false,cursor,page.next)?; tx.commit().map_err(err)?;
   cursor=page.next; if !page.more{break;}
  }
  client::mark_success(db,&s.device_id)
 }
}
