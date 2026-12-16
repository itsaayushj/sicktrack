# Desktop LAN sync integration candidate

Base: 44f8b0c8ae501ce9ef815f93073930e33ffc8882. No new dependencies or schema migration. The existing inbox is used for both incoming uploads and client downloads. The download cursor and inbox page commit together; the mounted UI is not modified by the network worker. The native worker runs every 30 seconds when enabled, with 5–300 second retry backoff. Manual Sync Now queues a run. The host must start its server explicitly each launch. Host auto-apply remains opt-in; client pairing enables auto-apply and automatic network exchange. Pending data is applied by the existing idle checkpoint (or manually after resetting the timer).

## Build gate

Quit all running SICKTRACK instances. From the repository root run `npm run build`, then `(cd src-tauri && cargo test && cargo check --examples)`. Do not install over the daily-use AppImage if any command fails. Build `npx tauri build --bundles appimage` only after these pass.

## Isolated two-instance test

Use two terminals, from the repository root, with the newly built AppImage. Neither instance should use your normal data directory. Ensure no existing process is listening on port 47831. Use new test directories (or move old test directories aside). In each terminal unset SICKTRACK_SYNC_KEY, SICKTRACK_SYNC_SANDBOX and SICKTRACK_SYNC_LIVE.

Host:
```
XDG_DATA_HOME="$HOME/.sicktrack-final-host/data" XDG_CACHE_HOME="$HOME/.sicktrack-final-host/cache" XDG_CONFIG_HOME="$HOME/.sicktrack-final-host/config" ./src-tauri/target/release/bundle/appimage/SICKTRACK_0.8.1_amd64.AppImage
```
Client:
```
XDG_DATA_HOME="$HOME/.sicktrack-final-client/data" XDG_CACHE_HOME="$HOME/.sicktrack-final-client/cache" XDG_CONFIG_HOME="$HOME/.sicktrack-final-client/config" ./src-tauri/target/release/bundle/appimage/SICKTRACK_0.8.1_amd64.AppImage
```
Verify each has its own `data/com.sicktrack.desktop/sicktrack.db`. If AppImage cannot run, use its extracted AppRun or the built binary with the same environment. On separate PCs use the same build and private LAN; no router port forwarding.

1. Host Analytics > Sync: start server, enable automatic application, create pairing code, Show pairing code and copy it privately. Client: paste code, request pairing; host approves; client claims. Clear clipboard afterward. Never paste the code in chat.
2. Create a unique task on host. Wait up to 90 seconds with client idle and timer reset. Verify client task appears. Complete on client; verify host completion. Delete on host; verify client deletion. Repeat with subject, session, milestone and progression reward; compare totals, not just presence.
3. Start a client timer; create host task. Confirm client pending count becomes positive and timer continues. Reset timer, leave idle 40 seconds, confirm task appears. Repeat in opposite direction.
4. Stop host server; create client task offline. Check client status reports failure and last success does not advance. Restart server; wait for retry (or Sync Now), verify task appears once. Restart both apps, explicitly restart host server, verify pairing and cursors persist. Toggle automatic network sync off and verify manual Sync Now still works.
5. Revoke client on host; verify next client exchange fails. Unpair client, verify local data remains. Re-pair only if intended; old local records can be uploaded again. Do not pair your real study database with a test profile.

## Limitations

Not production-certified: existing protocol uses authenticated application-level encryption over HTTP, not TLS; trusted clients can supply record origins; host approval claim can be lost on network failure; no discovery or Android support; host address changes require re-pairing; controlled reload can discard unsaved drafts. Network success means exchange acknowledged, not necessarily UI application. Existing merge policies and reward reconciliation need real cross-device testing. Host/client roles are mutually exclusive. Unpair does not remotely revoke credentials or erase already staged records; revoke on host as well. Automatic application may wait while a window is busy or a timer is paused. No actual Rust compile or full Vite build was possible in the patch authoring environment.
