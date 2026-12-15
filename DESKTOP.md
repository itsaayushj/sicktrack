# SICKTRACK Desktop 0.7.0 (candidate)

Arch: install existing Tauri dependencies plus `sudo pacman -S --needed libnotify libcanberra python` (notification daemon and a working sound theme/audio session required). Hyprland needs a StatusNotifier tray widget, e.g. Waybar tray. Close minimizes rather than quits; tray menu Show/Hide/Quit. Quit flushes queued storage writes. If no tray, restore from compositor task switching; use Ctrl+C in development. Alerts run once per Pomodoro phase, including overtime, while app runs. No alerts when fully exited. Appearance has toggles and a test button.

Run `npm install`, `npx tauri dev`. Verify storage, zoom, alerts, tray, close and reopen. Then `bash scripts/install-linux.sh` installs a release executable and desktop entry per user. Open `rofi -show drun`. Alternatively `npx tauri build` attempts AppImage and Debian packages; additional bundler dependencies may be needed. The installer is for Arch/current system libraries, not a universally portable binary.

Run `bash scripts/benchmark-linux.sh` while installed app is open, first idle then analytics. PSS apportions shared memory; RSS can double count. CPU is sampled over five seconds; subprocesses outside the tree are excluded.

Keep the same application identifier to retain SQLite data. Export a backup before updating. No cloud services. Source only: native build and runtime tests pending. Cargo.lock may update on first build.
