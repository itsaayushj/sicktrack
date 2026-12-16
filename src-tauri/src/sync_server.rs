use std::{net::{Ipv4Addr, SocketAddrV4, UdpSocket}, sync::Mutex};
use axum::{Router, routing::{get, post}, Json};
use serde::Serialize;
use tokio::sync::oneshot;
use tauri::{State,Manager};

const PORT: u16 = 47831;
#[derive(Clone, Serialize)]
pub struct Status { running: bool, address: Option<String> }
struct Running { address: String, stop: oneshot::Sender<()>, task: tauri::async_runtime::JoinHandle<()> }
#[derive(Default)]
pub struct Server(Mutex<Option<Running>>);
fn private(ip: Ipv4Addr) -> bool { ip.is_private() || ip.is_loopback() }
fn detect() -> Result<Ipv4Addr,String> {
    // UDP connect selects a route; no packet is sent.
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(super::err)?;
    socket.connect("192.0.2.1:9").map_err(super::err)?;
    match socket.local_addr().map_err(super::err)?.ip() {
        std::net::IpAddr::V4(ip) if private(ip) => Ok(ip),
        _ => Err("No private IPv4 route found; specify your LAN IPv4 address manually".into()),
    }
}
fn router(exchange: super::sync_exchange::Exchange) -> Router {
    Router::new().route("/health", get(|| async { Json(serde_json::json!({"service":"SICKTRACK", "status":"ok", "protocol":1})) })).route("/sync/v1/pull", post(super::sync_exchange::pull)).route("/sync/v1/push", post(super::sync_exchange::push)).route("/sync/v1/pair", post(super::sync_pairing::pair)).with_state(exchange)
}
#[tauri::command]
pub fn sync_server_start(app: tauri::AppHandle, server: State<Server>, bind_ip: Option<String>) -> Result<Status,String> {
    let runtime=app.state::<super::sync_app::Runtime>();
    let _guard=runtime.lock()?;
    if runtime.has_invitation()? {return Err("Cancel your outbound pairing request first".into());}
    {let store=app.state::<super::Store>();let db=store.db.lock().map_err(super::err)?;if super::sync_client::status(&db)?.is_some(){return Err("Unpair from your host before starting a server".into());}}
    let mut slot = server.0.lock().map_err(super::err)?;
    if let Some(r) = slot.as_ref() { return Ok(Status { running:true, address:Some(r.address.clone()) }); }
    let ip = match bind_ip { Some(s) => s.parse::<Ipv4Addr>().map_err(super::err)?, None => detect()? };
    if !private(ip) { return Err("Only private IPv4 or loopback addresses are allowed".into()); }
    let listener = std::net::TcpListener::bind(SocketAddrV4::new(ip,PORT)).map_err(super::err)?;
    listener.set_nonblocking(true).map_err(super::err)?;
    let address = format!("http://{}:{}",ip,PORT);
    let sandbox = if std::env::var("SICKTRACK_SYNC_SANDBOX").as_deref()==Ok("1") {
        Some(std::sync::Arc::new(Mutex::new(super::sync_exchange::Sandbox::new()?)))
    } else { None };
    let exchange = super::sync_exchange::Exchange { app:app.clone(), key: super::sync_exchange::key()?, sandbox };
    let (stop, rx) = oneshot::channel();
    let task = tauri::async_runtime::spawn(async move {
        match tokio::net::TcpListener::from_std(listener) {
            Ok(listener) => { if let Err(e) = axum::serve(listener,router(exchange)).with_graceful_shutdown(async { let _ = rx.await; }).await { log::error!("LAN server: {e}"); } },
            Err(e) => log::error!("LAN listener: {e}"),
        }
    });
    *slot = Some(Running { address:address.clone(), stop, task });
    Ok(Status { running:true, address:Some(address) })
}
#[tauri::command]
pub fn sync_server_stop(app: tauri::AppHandle, server: State<Server>) -> Result<Status,String> {
    if let Some(r) = server.0.lock().map_err(super::err)?.take() { let _ = r.stop.send(()); r.task.abort(); }
    super::sync_pairing::reject(&app);
    Ok(Status { running:false, address:None })
}
#[tauri::command]
pub fn sync_server_status(server: State<Server>) -> Result<Status,String> {
    let slot = server.0.lock().map_err(super::err)?;
    Ok(match slot.as_ref() { Some(r) => Status { running:true, address:Some(r.address.clone()) }, None => Status { running:false, address:None } })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn private_bind_only() { assert!(private("192.168.1.5".parse().unwrap())); assert!(!private("0.0.0.0".parse().unwrap())); assert!(!private("8.8.8.8".parse().unwrap())); }
}

pub fn pair_address(server: State<Server>)->Result<Option<String>,String>{
 let slot=server.0.lock().map_err(super::err)?;
 Ok(slot.as_ref().filter(|r|!r.address.starts_with("http://127.")).map(|r|r.address.clone()))
}
