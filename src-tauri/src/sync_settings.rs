use std::{fs,io,path::Path};
use super::Store;
#[cfg(unix)]
fn permissions(path:&Path,mode:u32)->io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path,fs::Permissions::from_mode(mode))
}
#[cfg(not(unix))]
fn permissions(_: &Path,_:u32)->io::Result<()> { Ok(()) }
pub fn private_dir(path:&Path)->io::Result<()> { permissions(path,0o700) }
pub fn secure_file(path:&Path)->io::Result<()> { permissions(path,0o600) }
pub fn secure_dir(dir:&Path)->io::Result<()> {
    private_dir(dir)?;
    for name in ["sicktrack.db","sicktrack.db-wal","sicktrack.db-shm","pairing-invite"] {
        let p=dir.join(name); if p.exists(){secure_file(&p)?;}
    }
    let backups=dir.join("backups");
    if backups.exists(){private_dir(&backups)?;for entry in fs::read_dir(backups)? {let entry=entry?;if entry.file_type()?.is_file(){secure_file(&entry.path())?;}}}
    Ok(())
}
pub fn remove_invite(dir:&Path){let _=fs::remove_file(dir.join("pairing-invite"));}
#[tauri::command]
pub fn sync_pending_count(store:tauri::State<Store>)->Result<i64,String>{
    let db=store.db.lock().map_err(super::err)?;
    db.query_row("SELECT count(*) FROM sync_inbox WHERE applied=0",[],|r|r.get(0)).map_err(super::err)
}
#[tauri::command]
pub fn sync_live_enabled()->bool {std::env::var("SICKTRACK_SYNC_LIVE").as_deref()==Ok("1") && std::env::var("SICKTRACK_SYNC_SANDBOX").as_deref()!=Ok("1")}
