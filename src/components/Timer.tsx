import React from 'react';
import { clock, Mode } from '../lib';
import type { Phase } from '../hooks/useTimer';
import { Pause, Play, Reset, Skip } from './Icons';

const R = 104;
const C = 2 * Math.PI * R;

interface TimerState {
  phase: Phase;
  elapsed: number;
  running: boolean;
  toggle: () => void;
  reset: (toFocus?: boolean) => void;
  skip: () => void;
}

function Stepper({ label, value, min, max, step, disabled, onChange }: {
  label: string; value: number; min: number; max: number; step: number; disabled: boolean; onChange: (v: number) => void;
}) {
  return (
    <div className="stepper" role="group" aria-label={`${label} minutes`}>
      <small>{label}</small>
      <button disabled={disabled || value <= min} onClick={() => onChange(Math.max(min, value - step))} aria-label={`Decrease ${label}`}>−</button>
      <span>{value}<small>m</small></span>
      <button disabled={disabled || value >= max} onClick={() => onChange(Math.min(max, value + step))} aria-label={`Increase ${label}`}>+</button>
    </div>
  );
}

export function Timer({ timer, mode, setMode, focus, rest, setFocus, setRest, subject, subjectColor, taskName }: {
  timer: TimerState;
  mode: Mode;
  setMode: (m: Mode) => void;
  focus: number;
  rest: number;
  setFocus: (n: number) => void;
  setRest: (n: number) => void;
  subject: string;
  subjectColor: string;
  taskName?: string;
}) {
  const { phase, elapsed, running } = timer;
  const pomodoro = mode === 'Pomodoro';
  const target = (phase === 'Focus' ? focus : rest) * 60;
  const overtime = pomodoro && elapsed >= target;
  const shown = pomodoro ? Math.abs(target - elapsed) : elapsed;
  const progress = pomodoro ? Math.min(1, elapsed / target) : (elapsed % 3600) / 3600;
  const onBreak = pomodoro && phase === 'Break';
  const text = (overtime ? "+" : "") + clock(shown);

  return (
    <section className="timer">
      <div className="tabs seg" role="tablist" aria-label="Timer mode">
        {(['Pomodoro', 'Stopwatch'] as Mode[]).map(m => (
          <button key={m} role="tab" aria-selected={mode === m} disabled={running || elapsed > 0} className={mode === m ? 'active' : ''} onClick={() => { if (m !== mode) { timer.reset(true); setMode(m); } }}>
            {m}
          </button>
        ))}
      </div>

      <div className={'ring' + (onBreak ? ' break' : '') + (overtime ? ' overtime' : '') + (running ? ' running' : '')}>
        <svg viewBox="0 0 240 240" role="timer" aria-label={`${text} ${pomodoro && !overtime ? 'remaining' : 'elapsed'}`}>
          <circle className="track" cx="120" cy="120" r={R} />
          <circle className="arc" cx="120" cy="120" r={R} strokeDasharray={C} strokeDashoffset={C * (1 - progress)} transform="rotate(-90 120 120)" />
          <text className="phase" x="120" y="84" textAnchor="middle">{overtime ? (onBreak ? 'Break overtime' : 'Overtime') : pomodoro ? phase : 'Stopwatch'}</text>
          <text className="time" x="120" y="132" textAnchor="middle" fontSize={text.length > 5 ? 40 : 54}>{text}</text>
          <foreignObject x="25" y="149" width="190" height="30"><div className="ring-subject"><i style={{background:subjectColor}}/>{subject || 'Pick a subject'}</div></foreignObject>
          {taskName && <foreignObject x="32" y="175" width="176" height="20"><div className="ring-task" title={taskName}>{taskName}</div></foreignObject>}
        </svg>
      </div>

      {overtime && <small className="overtime-total">{clock(target)} + {clock(shown)} = {clock(elapsed)} {onBreak ? 'on break' : 'studied'}</small>}
      <div className="controls">
        <button className="round ghost" onClick={() => timer.reset()} disabled={!elapsed} aria-label="Reset timer" title="Reset"><Reset /></button>
        <button className="round primary" onClick={timer.toggle} disabled={!subject} aria-label={running ? 'Pause' : 'Start'} title={running ? 'Pause' : 'Start'}>
          {running ? <Pause /> : <Play />}
        </button>
        <button className="round ghost" onClick={timer.skip} disabled={!pomodoro} aria-label={phase === 'Focus' ? 'Skip to break' : 'Skip to focus'} title={phase === 'Focus' ? 'Skip to break' : 'Skip to focus'}><Skip /></button>
      </div>

      <div className="steppers">
        {pomodoro ? (
          <>
            <Stepper label="Focus" value={focus} min={5} max={180} step={5} disabled={running || elapsed > 0} onChange={setFocus} />
            <Stepper label="Break" value={rest} min={1} max={60} step={1} disabled={running || elapsed > 0} onChange={setRest} />
          </>
        ) : (
          <small>Counts up. Time is saved whenever you pause.</small>
        )}
      </div>
    </section>
  );
}
