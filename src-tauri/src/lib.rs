use std::{collections::BTreeMap, fs, path::PathBuf, sync::Mutex};
use rusqlite::{Connection, params};
use tauri::{Emitter, Manager, State, menu::{Menu, MenuItem}, tray::TrayIconBuilder};
use std::sync::atomic::{AtomicBool, Ordering};
struct Quitting(AtomicBool);
#[tauri::command]
fn timer_alert(phase: String, sound: bool, notification: bool) {
 let message = if phase == "Focus" { "Focus interval complete" } else { "Break interval complete" };
 if notification { let _ = std::process::Command::new("notify-send").args(["--app-name=SICKTRACK", "SICKTRACK", message]).spawn().map(|mut child| std::thread::spawn(move || { let _ = child.wait(); })); }
 if sound { let _ = std::process::Command::new("canberra-gtk-play").args(["-i", "complete"]).spawn().map(|mut child| std::thread::spawn(move || { let _ = child.wait(); })); }
}
#[tauri::command]
fn quit_app(app: tauri::AppHandle) { app.state::<Quitting>().0.store(true, Ordering::SeqCst); app.exit(0); }
type Data = BTreeMap<String, String>;
struct Store { db: Mutex<Connection>, dir: PathBuf }
mod sync_foundation;
mod sync_records;
mod sync_merge;
mod sync_server;
mod sync_exchange;
mod sync_devices;
mod sync_pairing;
mod sync_settings;
mod sync_client;
mod sync_transport;
mod sync_app;
#[tauri::command]
fn sync_identity(store: State<Store>) -> Result<sync_foundation::Identity, String> {
 let db = store.db.lock().map_err(err)?;
 sync_foundation::identity(&db).map_err(err)
}
fn err(e: impl std::fmt::Display) -> String { e.to_string() }
fn read(db: &Connection) -> Result<Data,String> {
 let mut stmt=db.prepare("SELECT key,value FROM storage").map_err(err)?;
 let rows=stmt.query_map([], |r| Ok((r.get(0)?,r.get(1)?))).map_err(err)?;
 rows.collect::<Result<Data,_>>().map_err(err)
}
fn backup(store: &Store, db: &Connection, force: bool) -> Result<(),String> {
 let dir=store.dir.join("backups"); fs::create_dir_all(&dir).map_err(err)?; sync_settings::private_dir(&dir).map_err(err)?;
 let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(err)?.as_secs();
 let name=if force {format!("before-import-{}.json",now)} else {format!("daily-{}.json",now/86400)};
 let path=dir.join(name); if path.exists() {return Ok(())}
 let data=read(db)?; if data.is_empty(){return Ok(())}
 let temp=path.with_extension("tmp"); fs::write(&temp,serde_json::to_vec_pretty(&data).map_err(err)?).map_err(err)?; sync_settings::secure_file(&temp).map_err(err)?; fs::rename(temp,path).map_err(err)
}
#[tauri::command]
fn storage_load(store: State<Store>, legacy: Data) -> Result<Data,String> {
 let mut db=store.db.lock().map_err(err)?;
 backup(&store,&db,false)?;
 let tx=db.transaction().map_err(err)?;
 let initialized: i64=tx.query_row("SELECT count(*) FROM metadata WHERE key='initialized'",[],|r|r.get(0)).map_err(err)?;
 if initialized==0 { for (k,v) in legacy {tx.execute("INSERT OR IGNORE INTO storage VALUES (?1,?2)",params![k,v]).map_err(err)?;} tx.execute("INSERT INTO metadata VALUES ('initialized')",[]).map_err(err)?; }
 sync_records::seed(&tx)?;
 tx.commit().map_err(err)?; backup(&store,&db,false)?; read(&db)
}
#[tauri::command]
fn storage_set(store: State<Store>, key: String, value: String) -> Result<(),String> {
 let mut db=store.db.lock().map_err(err)?;
 let tx=db.transaction().map_err(err)?;
 sync_records::track(&tx,&key,&value)?;
 tx.execute("INSERT INTO storage VALUES (?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,value]).map_err(err)?;
 tx.commit().map_err(err)?;
 backup(&store,&db,false)
}
#[tauri::command]
fn storage_replace(store: State<Store>, data: Data) -> Result<(),String> {
 let mut db=store.db.lock().map_err(err)?; backup(&store,&db,true)?;
 let tx=db.transaction().map_err(err)?; tx.execute("DELETE FROM storage",[]).map_err(err)?;
 for (k,v) in data {tx.execute("INSERT INTO storage VALUES (?1,?2)",params![k,v]).map_err(err)?;} sync_records::seed(&tx)?; tx.commit().map_err(err)
}
#[tauri::command]
fn interface_zoom(window: tauri::WebviewWindow, scale: f64) -> Result<(),String> {window.set_zoom(scale.clamp(0.7,1.5)).map_err(err)}
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
 tauri::Builder::default().setup(|app| {
  app.manage(Quitting(AtomicBool::new(false)));
  app.manage(sync_server::Server::default());
  app.manage(sync_pairing::Pairing::default());
  app.manage(sync_app::Runtime::default());
  let show = MenuItem::with_id(app, "show", "Show SICKTRACK", true, None::<&str>)?;
  let hide = MenuItem::with_id(app, "hide", "Hide window", true, None::<&str>)?;
  let quit = MenuItem::with_id(app, "quit", "Quit SICKTRACK", true, None::<&str>)?;
  let start = MenuItem::with_id(app, "lan-start", "Start LAN health server", true, None::<&str>)?;
  let stop = MenuItem::with_id(app, "lan-stop", "Stop LAN health server", true, None::<&str>)?;
  let apply = MenuItem::with_id(app, "lan-apply", "Apply pending sync (reload)", true, None::<&str>)?;
  let invite=MenuItem::with_id(app,"pair-create","Create pairing invitation",true,None::<&str>)?;
  let approve=MenuItem::with_id(app,"pair-approve","Approve pairing request",true,None::<&str>)?;
  let reject=MenuItem::with_id(app,"pair-reject","Reject pairing request",true,None::<&str>)?;
  let menu = Menu::with_items(app, &[&show, &hide, &start, &stop, &apply, &invite, &approve, &reject, &quit])?;
  let mut tray = TrayIconBuilder::new().menu(&menu).tooltip("SICKTRACK").on_menu_event(|app,event| {
    if let Some(w)=app.get_webview_window("main") { match event.id.as_ref() {
      "show" => { let _=w.show(); let _=w.unminimize(); let _=w.set_focus(); },
      "hide" => { let _=w.hide(); },
      "lan-start" => { match sync_server::sync_server_start(app.clone(), app.state(), None) { Ok(_) => { let _=std::process::Command::new("notify-send").args(["SICKTRACK", "LAN health server started on port 47831"]).spawn(); }, Err(e) => { let _=std::process::Command::new("notify-send").args(["SICKTRACK LAN error", &e]).spawn(); } } },
      "lan-apply" => { let _=w.show(); let _=w.emit("sync-apply-pending", ()); },
      "pair-create" => { let result=sync_pairing::create(app); let message=result.err().unwrap_or("Invitation created (5 minutes)".into()); let _=std::process::Command::new("notify-send").args(["SICKTRACK",&message]).spawn(); },
      "pair-approve" => { let result=sync_pairing::approve(app); let message=result.err().unwrap_or("Pairing approved".into()); let _=std::process::Command::new("notify-send").args(["SICKTRACK",&message]).spawn(); },
      "pair-reject" => { sync_pairing::reject(app); },
      "lan-stop" => { let _=sync_server::sync_server_stop(app.clone(),app.state()); },
      "quit" => { let _=w.emit("desktop-quit", ()); }, _=>{} } }
  });
  if let Some(icon)=app.default_window_icon() { tray=tray.icon(icon.clone()); }
  tray.build(app)?;
  let dir=app.path().app_data_dir()?; fs::create_dir_all(&dir)?;
  sync_settings::secure_dir(&dir)?;
  sync_settings::remove_invite(&dir);
  let db=Connection::open(dir.join("sicktrack.db"))?;
  db.busy_timeout(std::time::Duration::from_secs(5))?;
  sync_settings::secure_file(&dir.join("sicktrack.db"))?;
  db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; CREATE TABLE IF NOT EXISTS storage(key TEXT PRIMARY KEY,value TEXT NOT NULL); CREATE TABLE IF NOT EXISTS metadata(key TEXT PRIMARY KEY);")?;
  sync_foundation::migrate(&db)?;
  sync_records::migrate(&db).map_err(std::io::Error::other)?;
  sync_merge::migrate(&db).map_err(std::io::Error::other)?;
  sync_exchange::init_inbox(&db).map_err(std::io::Error::other)?;
  sync_devices::migrate(&db).map_err(std::io::Error::other)?;
  sync_client::migrate(&db).map_err(std::io::Error::other)?;
  sync_settings::secure_dir(&dir)?;
  app.manage(Store{db:Mutex::new(db),dir});
  sync_app::start(app.handle().clone());
  let handle=app.handle().clone();
  std::thread::spawn(move || loop { std::thread::sleep(std::time::Duration::from_secs(1)); sync_pairing::expire(&handle); });
  if cfg!(debug_assertions) {app.handle().plugin(tauri_plugin_log::Builder::default().level(log::LevelFilter::Info).build())?;}
  Ok(())
 }).on_window_event(|window,event| { if let tauri::WindowEvent::CloseRequested { api, .. } = event { if !window.state::<Quitting>().0.load(Ordering::SeqCst) { api.prevent_close(); let _=window.hide(); } } }).invoke_handler(tauri::generate_handler![storage_load,storage_set,storage_replace,interface_zoom,timer_alert,quit_app,sync_identity,sync_server::sync_server_start,sync_server::sync_server_stop,sync_server::sync_server_status,sync_exchange::sync_apply_pending,sync_devices::sync_devices_list,sync_devices::sync_device_revoke,sync_settings::sync_pending_count,sync_settings::sync_live_enabled,sync_pairing::sync_pair_status,sync_pairing::sync_pair_create,sync_pairing::sync_pair_approve,sync_pairing::sync_pair_cancel,sync_app::client_status,sync_app::client_pair_request,sync_app::client_pair_claim,sync_app::client_pair_cancel,sync_app::client_forget,sync_app::client_auto,sync_app::client_now]).run(tauri::generate_context!()).expect("error while building tauri application");
}
