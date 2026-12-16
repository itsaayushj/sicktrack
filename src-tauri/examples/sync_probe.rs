//! Isolated manual and automatic client; never opens the desktop database.
#![allow(dead_code)]
#[path="../src/sync_foundation.rs"] mod sync_foundation;
#[path="../src/sync_records.rs"] mod sync_records;
#[path="../src/sync_merge.rs"] mod sync_merge;
#[path="../src/sync_client.rs"] mod sync_client;
#[path="../src/sync_transport.rs"] mod sync_transport;
#[path="../src/sync_worker.rs"] mod sync_worker;
fn err(e:impl std::fmt::Display)->String{e.to_string()}
#[tokio::main(flavor="current_thread")]
async fn main()->Result<(),String>{
 let args:Vec<String>=std::env::args().collect();
 let home=std::env::var("HOME").map_err(err)?;
 let dir=std::path::Path::new(&home).join(".sicktrack-sync-probe");
 #[cfg(unix)] {use std::os::unix::fs::{DirBuilderExt,PermissionsExt}; std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).map_err(err)?; std::fs::set_permissions(&dir,std::fs::Permissions::from_mode(0o700)).map_err(err)?;}
 // Hold an OS-backed exclusive lock for the lifetime of every probe command.
 let lock=std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(dir.join("probe.lock")).map_err(err)?;
 lock.try_lock().map_err(|e|format!("Cannot lock probe database (another probe may be running): {e}"))?;
 let mut db=rusqlite::Connection::open(dir.join("client.db")).map_err(err)?;
 db.execute_batch("CREATE TABLE IF NOT EXISTS storage(key TEXT PRIMARY KEY,value TEXT NOT NULL)").map_err(err)?;
 sync_foundation::migrate(&db).map_err(err)?; sync_records::migrate(&db)?; sync_merge::migrate(&db)?; sync_client::migrate(&db)?;
 let transport=sync_transport::Transport::new()?;
 match args.get(1).map(String::as_str){
 Some("pair")=>{if sync_client::status(&db)?.is_some(){return Err("Already paired".into());} let address=args.get(2).ok_or("Missing address")?;
 let invite=std::fs::read_to_string(std::path::PathBuf::from(std::env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{home}/.local/share"))).join("com.sicktrack.desktop/pairing-invite")).map_err(err)?;
 let key:[u8;32]=hex::decode(invite.trim()).map_err(err)?.try_into().map_err(|_|"Invalid invitation")?;
 let r=transport.send(address,"pair",serde_json::json!({"action":"request","name":"Rust Sync Probe"}),&key,None).await?; if r["status"]!="pending"{return Err("Unexpected pairing response".into());}
 println!("Approve in SICKTRACK, then press Enter"); let mut line=String::new(); std::io::stdin().read_line(&mut line).map_err(err)?;
 let r=transport.send(address,"pair",serde_json::json!({"action":"claim"}),&key,None).await?; if r["status"]!="approved"{return Err("Not approved".into());}
 let id=r["device_id"].as_str().ok_or("Missing ID")?; let secret:[u8;32]=hex::decode(r["key"].as_str().ok_or("Missing key")?).map_err(err)?.try_into().map_err(|_|"Invalid key")?; sync_client::enroll(&db,address,id,&secret)?; println!("Paired");}
 Some("sync")=>{transport.sync(&mut db).await?; println!("Sync completed (uploads acknowledged as queued)");}

 Some(action @ ("add-test-task" | "complete-test-task" | "delete-test-task"))=>{
    let tx = db.transaction().map_err(err)?;
    let mut tasks = {
        let mut stmt = tx.prepare(
            "SELECT payload FROM sync_records WHERE collection='tasks' AND deleted=0"
        ).map_err(err)?;
        let rows = stmt.query_map([], |r| r.get::<_,String>(0))
            .map_err(err)?
            .collect::<Result<Vec<_>,_>>().map_err(err)?;
        rows.iter().map(|r| serde_json::from_str::<serde_json::Value>(r))
            .collect::<Result<Vec<_>,_>>().map_err(err)?
    };

    let id = "rust-probe-test-task-7b";
    let pos = tasks.iter().position(|t| t["id"].as_str()==Some(id));

    match action {
        "add-test-task" => {
            if pos.is_some() {
                return Err("Test task already exists".into());
            }
            let date: String = tx.query_row(
                "SELECT date('now','localtime')", [], |r| r.get(0)
            ).map_err(err)?;

            tasks.push(serde_json::json!({
                "id": id,
                "name": "RUST CLIENT TEST 7B",
                "date": date,
                "done": false,
                "pomos": 1,
                "estimateMin": 25,
                "repeat": "none",
                "subject": ""
            }));
        },
        "complete-test-task" => {
            let i = pos.ok_or("Test task missing")?;
            tasks[i]["done"] = serde_json::json!(true);
        },
        "delete-test-task" => {
            let i = pos.ok_or("Test task missing")?;
            tasks.remove(i);
        },
        _ => unreachable!()
    }

    let raw = serde_json::to_string(&tasks).map_err(err)?;
    sync_records::track(&tx, "tasks", &raw)?;

    tx.execute(
        "INSERT INTO storage(key,value) VALUES ('tasks',?1)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        [&raw]
    ).map_err(err)?;

    tx.commit().map_err(err)?;
    println!("Local test task operation completed: {}", action);
 }
 Some("watch")=>{
    let interval=args.get(2).map(|v|v.parse::<u64>().map_err(err)).transpose()?.unwrap_or(30);
    sync_worker::watch(&mut db,&transport,interval).await?;
 }
 Some("status")=>{},
 _=>return Err("Use pair ADDRESS, sync, watch [SECONDS], status, add-test-task, complete-test-task, or delete-test-task".into())}
 println!("{}",serde_json::to_string_pretty(&sync_client::status(&db)?).map_err(err)?); Ok(())
}
