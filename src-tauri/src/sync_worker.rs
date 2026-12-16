//! Automatic client scheduling. Owns the database connection exclusively while running.
use super::{sync_client, sync_transport::Transport};
use rusqlite::Connection;
use std::time::Duration;

const MAX_BACKOFF: u64 = 300;

fn retry_delay(failures: u32) -> Duration {
    Duration::from_secs(5u64.saturating_mul(1u64 << failures.saturating_sub(1).min(6)).min(MAX_BACKOFF))
}

pub async fn watch(db: &mut Connection, transport: &Transport, interval: u64) -> Result<(), String> {
    if !(5..=3600).contains(&interval) { return Err("Interval must be 5–3600 seconds".into()); }
    if sync_client::status(db)?.is_none() { return Err("Not paired".into()); }
    let (tx, mut rx) = tokio::sync::mpsc::channel::<bool>(1);
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        loop {
            let mut line = String::new();
            match stdin.read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => match line.trim() {
                    "" | "sync" => { let _ = tx.try_send(true); },
                    "quit" | "q" => { let _ = tx.blocking_send(false); break; },
                    _ => eprintln!("Enter/sync = Sync Now; quit = stop"),
                }
            }
        }
    });
    println!("Automatic sync every {interval}s. Enter = Sync Now; quit = stop.");
    let mut failures = 0u32;
    loop {
        println!("Status: syncing");
        let delay = match transport.sync(db).await {
            Ok(()) => {
                failures = 0;
                let status = sync_client::status(db)?.ok_or("Pairing missing")?;
                println!("Status: connected; last_sync={:?}; upload={}; download={}", status.last_sync, status.upload_cursor, status.download_cursor);
                Duration::from_secs(interval)
            },
            Err(e) => {
                failures = failures.saturating_add(1);
                let delay = retry_delay(failures);
                eprintln!("Status: sync failed; {e}; retry in {}s", delay.as_secs());
                delay
            }
        };
        // Single worker: manual requests are coalesced and never overlap an active sync.
        // EOF disables interactive commands but leaves automatic synchronization running.
        tokio::select! {
            _ = tokio::time::sleep(delay) => {},
            command = rx.recv(), if !rx.is_closed() || !rx.is_empty() => {
                match command {
                    Some(false) => return Ok(()),
                    Some(true) => {},
                    None => tokio::time::sleep(delay).await,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retry_backoff_is_bounded() {
        let actual: Vec<u64> = (1..=9).map(|n| retry_delay(n).as_secs()).collect();
        assert_eq!(actual, vec![5,10,20,40,80,160,300,300,300]);
        assert_eq!(retry_delay(u32::MAX).as_secs(), 300);
    }
}
