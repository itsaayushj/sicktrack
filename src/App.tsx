import { Analytics, type BreakLog } from './components/Analytics';
import React, { useEffect, useMemo, useState } from 'react';
import type { EChartsOption } from 'echarts';
import {
  addDays, clock, dayKey, fmtDur, Mode, Session,
  shortDate, stored, subjectColors, Task, themes, weekStart
} from './lib';
import { useTimer } from './hooks/useTimer';
import { Timer } from './components/Timer';
import { TaskPanel } from './components/TaskPanel';
import { Monthly } from './components/Monthly';
import { Heatmap } from './components/Heatmap';
import { Chart } from './components/Chart';
import { GoalsPanel, SubjectsPanel, WeekPanel } from './components/Panels';
import { Layout } from './components/Layout';

const WEEKDAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

export default function App() {
  const [theme, setTheme] = stored('theme', 'AMOLED');
  const [subjects, setSubjects] = stored<string[]>('subjects', []);
  const [sessions, setSessions] = stored<Session[]>('sessions', []);
  const [breaks, setBreaks] = stored<BreakLog[]>('break-history-v5', []);
  const [tasks, setTasks] = stored<Task[]>('tasks', []);
  const [colors, setColors] = stored<Record<string, string>>('subject-custom-colors', {});
  const [archived, setArchived] = stored<string[]>('archived-subjects', []);
  const [longGoals, setLongGoals] = stored<
    { id: string; text: string; done: boolean }[]
  >('long-goals', []);

  const [goalText, setGoalText] = useState('');
  const [goals, setGoals] = stored<number[]>('goals', [35, 140]);
  const [focus, setFocus] = stored('focus', 25);
  const [rest, setRest] = stored('rest', 5);
  const [overtime, setOvertime] = stored('pomodoro-overtime', true);
  const [breakOvertime, setBreakOvertime] = stored('break-overtime', true);
  const [recoveryMinutes, setRecoveryMinutes] = useState('');

  const [selected, setSelected] = stored('selected-subject', subjects[0] || '');
  const [mode, setMode] = stored<Mode>('timer-mode', 'Pomodoro');
  const [activeTask, setActiveTask] = stored<string>('active-task-v42', '');
  const [focusView, setFocusView] = useState(false);
  const [page, setPage] = useState(false);
  const [weeksBack, setWeeksBack] = useState(0);
  const [year, setYear] = useState(new Date().getFullYear());

  const palette = themes[theme] || themes.AMOLED;
  const [bg, panel, surface, fg, muted] = palette;
  const today = dayKey();

  // Keep the entire browser viewport consistent with the active theme.
  useEffect(() => {
    document.documentElement.style.backgroundColor = bg;
    document.body.style.backgroundColor = bg;
  }, [bg]);

  const timer = useTimer({
    subject: selected,
    taskId: activeTask || undefined,
    mode,
    focusMin: focus,
    restMin: rest,
    overtime,
    breakOvertime,

    onBreak: (id, date, seconds, planned, startedAt) =>
      setBreaks(xs => [
        ...xs.filter(x => x.id !== id),
        { id, date, seconds, planned, startedAt }
      ]),

    onSession: (
      subject, seconds, id, taskId,
      completedPomo, date, startedAt, planned
    ) =>
      setSessions(s => [
        ...s.filter(x => x.id !== id),
        ...(seconds > 0
          ? [{
              date: date || dayKey(),
              subject,
              seconds,
              id,
              taskId,
              completedPomo,
              startedAt,
              planned
            }]
          : [])
      ]),
  });

  useEffect(() => {
    document.title = timer.running
      ? `${
          mode === 'Pomodoro' &&
          timer.elapsed >= (timer.phase === 'Focus' ? focus : rest) * 60
            ? '+'
            : ''
        }${clock(
          mode === 'Pomodoro'
            ? Math.abs(
                (timer.phase === 'Focus' ? focus : rest) * 60 -
                timer.elapsed
              )
            : timer.elapsed
        )} · ${
          timer.phase === 'Focus' || mode === 'Stopwatch'
            ? selected
            : 'Break'
        }`
      : 'SICKTRACK';
  });

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setFocusView(false);
    };

    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  }, []);

  const startTask = (t: Task) => {
    if (!t.subject || archived.includes(t.subject)) return;

    timer.startFor(t.subject, t.id);
    setSelected(t.subject);
    setActiveTask(t.id);
  };

  const selectSubject = (s: string) => {
    if (activeTask || selected !== s) timer.reset(true);
    setActiveTask('');
    setSelected(s);
  };

  const taskStats = (id: string) => ({
    seconds:
      sessions
        .filter(s => s.taskId === id)
        .reduce((a, s) => a + s.seconds, 0) +
      (activeTask === id ? timer.live : 0),

    completed: sessions.filter(
      s => s.taskId === id && s.completedPomo
    ).length
  });

  // ---- totals ------------------------------------------------------------

  const byDay = useMemo(() => {
    const m = new Map<string, number>();

    for (const s of sessions) {
      m.set(s.date, (m.get(s.date) || 0) + s.seconds);
    }

    return m;
  }, [sessions]);

  const sum = (keys: string[]) =>
    keys.reduce((a, k) => a + (byDay.get(k) || 0), 0);

  const rangeKeys = (start: Date, n: number) =>
    Array.from({ length: n }, (_, i) => dayKey(addDays(start, i)));

  const todaySessions = sessions.filter(s => s.date === today);

  const todayBySubject = (s: string) =>
    todaySessions
      .filter(x => x.subject === s)
      .reduce((a, x) => a + x.seconds, 0) +
    (s === selected ? timer.live : 0);

  const todayTotal = (byDay.get(today) || 0) + timer.live;

  const thisWeekStart = weekStart(new Date());
  const shownStart = addDays(thisWeekStart, -7 * weeksBack);
  const days = rangeKeys(shownStart, 7);
  const weekTotal = sum(days);

  const previousDays = rangeKeys(addDays(shownStart, -7), 7);

  const elapsedDays = weeksBack
    ? 7
    : days.filter(d => d <= today).length;

  const previousTotal = sum(previousDays.slice(0, elapsedDays));

  const comparison: EChartsOption = {
    animation: false,

    tooltip: {
      trigger: 'axis',
      confine: true,
      backgroundColor: panel,
      borderColor: surface,
      textStyle: {
        color: fg,
        fontSize: 11
      },
      extraCssText:
        'border-radius:8px;box-shadow:0 4px 16px #0004;pointer-events:none;',
      axisPointer: {
        type: 'line',
        lineStyle: {
          color: muted,
          type: 'dashed'
        }
      },
      valueFormatter: v =>
        v == null || v === '-' || !Number.isFinite(Number(v))
          ? '—'
          : fmtDur(Number(v))
    },

    grid: {
      left: 44,
      right: 10,
      top: 24,
      bottom: 20
    },

    legend: {
      top: 0,
      textStyle: {
        color: muted,
        fontSize: 10
      }
    },

    xAxis: {
      type: 'category',
      data: WEEKDAYS,
      axisLabel: {
        color: muted
      }
    },

    yAxis: {
      type: 'value',
      min: 0,
      minInterval: 60,
      axisLabel: {
        color: muted,
        formatter: (v: number) => fmtDur(v)
      },
      splitLine: {
        lineStyle: {
          color: surface
        }
      }
    },

    series: [
      {
        name: 'Selected week',
        type: 'line',
        symbol: 'circle',
        symbolSize: 4,
        itemStyle: {
          color: palette[5]
        },
        data: days.map((_, i) =>
          i < elapsedDays
            ? sum(days.slice(0, i + 1))
            : null
        )
      },
      {
        name: 'Previous week',
        type: 'line',
        symbol: 'none',
        lineStyle: {
          type: 'dashed',
          color: muted
        },
        itemStyle: {
          color: muted
        },
        data: previousDays.map((_, i) =>
          sum(previousDays.slice(0, i + 1))
        )
      }
    ]
  };

  const goalWeek = sum(
    rangeKeys(thisWeekStart, 7).filter(k => k <= today)
  );

  const goalMonth = sum(
    [...byDay.keys()].filter(k =>
      k.startsWith(today.slice(0, 7))
    )
  );

  const weekOptions = Array.from({ length: 12 }, (_, i) => {
    const start = addDays(thisWeekStart, -7 * i);

    return {
      value: i,
      label:
        i === 0
          ? 'This week'
          : i === 1
            ? 'Last week'
            : `${shortDate(start)} – ${shortDate(addDays(start, 6))}`
    };
  });

  const firstYear = sessions.reduce(
    (a, s) => Math.min(a, +s.date.slice(0, 4)),
    new Date().getFullYear()
  );

  const years = Array.from(
    {
      length:
        new Date().getFullYear() -
        Math.min(firstYear, new Date().getFullYear() - 2) +
        1
    },
    (_, i) => new Date().getFullYear() - i
  );

  // ---- chart -------------------------------------------------------------

  const chart = useMemo<EChartsOption>(() => ({
    animationDuration: 300,

    textStyle: {
      color: muted
    },

    tooltip: {
      trigger: 'axis',
      confine: true,
      backgroundColor: panel,
      borderColor: surface,
      textStyle: {
        color: fg
      },
      valueFormatter: (v: any) =>
        fmtDur(Math.round(+v * 3600))
    },

    grid: {
      left: 34,
      right: 6,
      top: 10,
      bottom: 22
    },

    xAxis: {
      type: 'category',
      data: WEEKDAYS,
      axisTick: {
        show: false
      },
      axisLine: {
        lineStyle: {
          color: surface
        }
      },
      axisLabel: {
        color: muted
      }
    },

    yAxis: {
      type: 'value',
      axisLabel: {
        color: muted,
        formatter: '{value}h'
      },
      splitLine: {
        lineStyle: {
          color: surface
        }
      }
    },

    series: subjects.map((s, i) => ({
      name: s,
      type: 'bar',
      stack: 'time',
      barWidth: '54%',
      itemStyle: {
        color: colors[s] || subjectColors[i % subjectColors.length]
      },
      data: days.map(d =>
        +(
          sessions
            .filter(x => x.date === d && x.subject === s)
            .reduce((a, x) => a + x.seconds, 0) / 3600
        ).toFixed(2)
      )
    }))
  }), [sessions, subjects, days.join(), theme, colors]);

  const css = Object.fromEntries(
    [
      'bg',
      'panel',
      'surface',
      'fg',
      'muted',
      'accent',
      'secondary',
      'green'
    ].map((k, i) => ['--' + k, palette[i]])
  ) as React.CSSProperties;

  css.colorScheme = theme === 'Paper' ? 'light' : 'dark';

  return (
    <main
      className={page ? 'analytics-workspace' : undefined}
      style={css}
    >
      <header className="app-header">
        <button
          type="button"
          className="brand"
          aria-label="SICKTRACK — go to Dashboard"
          onClick={() => {
            setPage(false);
            setFocusView(false);
          }}
        >
          <strong>SICKTRACK</strong>
          <span className="tag">Make every minute count.</span>
        </button>

        <nav className="top-nav" aria-label="Main navigation">
          <button
            className={!page ? 'active' : ''}
            onClick={() => {
              setPage(false);
              setFocusView(false);
            }}
          >
            Dashboard
          </button>

          <button
            className={page ? 'active' : ''}
            onClick={() => setPage(true)}
          >
            Analytics
          </button>
        </nav>

        <div className="header-actions">
          {!page && (
            <button
              className="focus-toggle"
              onClick={() => setFocusView(v => !v)}
            >
              {focusView ? 'Exit focus' : 'Focus mode'}
            </button>
          )}

          <span className="date">
            {new Date().toLocaleDateString(undefined, {
              weekday: 'long',
              month: 'long',
              day: 'numeric'
            })}
          </span>
        </div>
      </header>

      {timer.recovery && (
        <div className="modal-backdrop">
          <div
            className="modal"
            role="dialog"
            aria-modal="true"
          >
            <h2>Your timer is still running</h2>
            <h1>{clock(timer.elapsed)}</h1>

            <small>
              Did you forget to stop? Enter the actual minutes
              studied to correct it.
            </small>

            <input
              type="number"
              min="0"
              step="0.01"
              placeholder="Actual minutes"
              value={recoveryMinutes}
              onChange={e => setRecoveryMinutes(e.target.value)}
            />

            <button
              onClick={() => timer.resolveRecovery('continue')}
            >
              Continue session
            </button>

            <button
              onClick={() =>
                timer.resolveRecovery(
                  'save',
                  recoveryMinutes === ''
                    ? undefined
                    : Number(recoveryMinutes) * 60
                )
              }
            >
              Save session
            </button>

            <button
              onClick={() => timer.resolveRecovery('discard')}
            >
              Discard session
            </button>
          </div>
        </div>
      )}

      {page ? (
        <Analytics
          sessions={sessions}
          setSessions={setSessions}
          tasks={tasks}
          subjects={subjects}
          colors={colors}
          theme={theme}
          setTheme={setTheme}
          breaks={breaks}
          goals={goals}
          focus={focus}
          locked={timer.running || timer.elapsed > 0}
          overtime={overtime}
          setOvertime={setOvertime}
          breakOvertime={breakOvertime}
          setBreakOvertime={setBreakOvertime}
          longGoals={longGoals}
          setLongGoals={setLongGoals}
        />
      ) : focusView ? (
        <div className="focus-view">
          <div className="focus-total">
            <small>STUDIED TODAY</small>
            <h1>{fmtDur(todayTotal)}</h1>
          </div>

          <Timer
            timer={timer}
            mode={mode}
            setMode={setMode}
            focus={focus}
            rest={rest}
            setFocus={setFocus}
            setRest={setRest}
            subject={selected}
            subjectColor={
              colors[selected] ||
              subjectColors[
                Math.max(0, subjects.indexOf(selected)) %
                subjectColors.length
              ]
            }
            taskName={
              tasks.find(t => t.id === activeTask)?.name
            }
          />
        </div>
      ) : (
        <Layout
          analytics={() => setPage(true)}

          left={
            <SubjectsPanel
              subjects={
                subjects.filter(s => !archived.includes(s))
              }

              colors={colors}

              onEdit={(old, name, color) => {
                if (!old) {
                  setSubjects(xs => [...xs, name]);
                } else if (old !== name) {
                  setSubjects(xs =>
                    xs.map(x => x === old ? name : x)
                  );

                  setSessions(xs =>
                    xs.map(x =>
                      x.subject === old
                        ? { ...x, subject: name }
                        : x
                    )
                  );

                  setTasks(xs =>
                    xs.map(x =>
                      x.subject === old
                        ? { ...x, subject: name }
                        : x
                    )
                  );

                  if (selected === old) setSelected(name);
                } else if (!subjects.includes(name)) {
                  setSubjects(xs => [...xs, name]);
                }

                setColors(xs => ({
                  ...xs,
                  [name]: color
                }));

                if (!selected) setSelected(name);
              }}

              onArchive={s => {
                setArchived(xs => [...xs, s]);

                if (selected === s) {
                  setSelected(
                    subjects.find(
                      x => x !== s && !archived.includes(x)
                    ) || ''
                  );
                }
              }}

              allSubjects={subjects}
              selected={selected}
              setSelected={selectSubject}
              locked={timer.running || timer.elapsed > 0}
              todayBySubject={todayBySubject}
              todayTotal={todayTotal}

              addSubject={s => {
                if (!subjects.includes(s)) {
                  setSubjects([...subjects, s]);

                  if (!selected) setSelected(s);
                }
              }}

              openAnalytics={() => setPage(true)}
            />
          }

          center={
            <div className="middle">
              <Timer
                timer={timer}
                mode={mode}
                setMode={setMode}
                focus={focus}
                rest={rest}
                setFocus={setFocus}
                setRest={setRest}
                subject={selected}
                taskName={
                  tasks.find(t => t.id === activeTask)?.name
                }
                subjectColor={
                  colors[selected] ||
                  subjectColors[
                    Math.max(0, subjects.indexOf(selected)) %
                    subjectColors.length
                  ]
                }
              />

              <TaskPanel
                subjects={
                  subjects.filter(s => !archived.includes(s))
                }
                tasks={tasks}
                setTasks={setTasks}
                focus={focus}
                rest={rest}
                onStart={startTask}
                activeTask={activeTask}
                taskStats={taskStats}
              />
            </div>
          }

          right={collapse => (
            <aside>
              <WeekPanel
                onCollapse={collapse}
                weeksBack={weeksBack}
                setWeeksBack={setWeeksBack}
                options={weekOptions}
                total={weekTotal}
                previous={previousTotal}
                range={
                  `${shortDate(shownStart)} – ${
                    shortDate(addDays(shownStart, 6))
                  }`
                }
                option={comparison}
              />

              <Monthly byDay={byDay} />

              <GoalsPanel
                goals={goals}
                setGoals={setGoals}
                week={goalWeek}
                month={goalMonth}
                daily={todayTotal}
              />
            </aside>
          )}
        />
      )}
    </main>
  );
}