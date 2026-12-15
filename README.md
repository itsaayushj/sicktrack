# SICKTRACK
## Installation — Arch Linux

Install SICKTRACK with a single command:

```bash
curl -fsSL https://raw.githubusercontent.com/itsaayushj/sicktrack/desktop/install.sh | bash
```

Launch SICKTRACK from your application menu or run `sicktrack` in your terminal.

Alternatively, download the AppImage from the [Releases page](https://github.com/itsaayushj/sicktrack/releases/latest).

**Supported platform:** Arch Linux (x86_64).

No account required. No subscriptions. Your data stays on your device.
Frontend prototype (React + Vite + ECharts). Run `npm install` then `npm run dev`.

- Data lives in browser localStorage. No backend or Tauri wrapper yet.
- The dashboard is built to fit one screen (no page scroll). Themes are in Detailed analytics > Appearance.
- Timer has no Finish button: studied time is saved automatically when you pause, reset, skip, or a pomodoro completes. Refreshing the page loses a running timer (anything already paused is saved).
- Tasks are dated, with manual estimated pomodoros; recurring tasks and carryover are not implemented.

## Structure
- `src/App.tsx` state and layout
- `src/hooks/useTimer.ts` timer + auto-save logic
- `src/components/` Timer, TaskPanel (date strip), Heatmap (SVG year view), Menu (week/year dropdown), Panels, Chart

## v0.4 prototype
Monthly calendar, subject editing and archiving, daily goals, study log, recurring tasks and milestones. Existing localStorage keys retained. Timer restores paused at last checkpoint; closed time is not counted. Recurrence is daily/weekly and generated when dashboard opens. Weekly planning uses existing seven-day task strip. No SQLite yet. Browser testing required.

### 0.4.1
Resizable sidebars with collapse rails, cumulative weekly comparison, compact task list and editable estimates. Duplicate unfinished tasks merge on the same date, subject and recurrence. Existing data keys unchanged. Browser/build verification pending.

### v0.4.2
Focus mode is a separate timer-only view (Escape exits); sidebar preferences remain intact. Task play buttons start a session linked to the task and its subject. Untagged tasks cannot start a timer. Completed focus intervals count toward task progress; skipped intervals only contribute elapsed time. Existing sessions remain valid without task IDs. Task tracking uses existing localStorage, not SQLite.

### v0.4.5
Break overtime is enabled by default, independently configurable from focus overtime. Breaks continue across tab closure until paused or skipped; no break time is included in study sessions or Pomodoro counts. Historical break analytics are not yet stored.

### v0.4.6
- Align dashboard columns by moving the statistics collapse control into the weekly performance header.
- Existing graph tooltip and timer behavior retained.
