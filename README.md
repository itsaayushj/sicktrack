# SICKTRACK
Frontend prototype. Run `npm install` then `npm run dev`. AMOLED is the initial theme; change it in Detailed analytics. Data is stored in browser localStorage. No backend or Tauri wrapper yet. Timer sessions are saved on Finish or completed focus countdown; refreshing loses an active timer. Tasks are dated, with manual estimated pomodoros; recurring tasks and carryover are not implemented. Analytics uses recorded sessions, not mock data. 

## v0.2
Compact viewport dashboard, circular timer, custom duration controls, annual SVG heatmap, and single analytics entry. Existing localStorage data and selected theme are retained. New profiles start with AMOLED and no subjects. Timer reset discards the current session after confirmation; stopwatch Stop & save records it. Pomodoro focus completion saves automatically and waits for the break to be started.
