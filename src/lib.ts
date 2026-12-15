import {getStored,setStored} from './storage';
import { useEffect, useState } from 'react';

export type Session = { date: string; subject: string; seconds: number; id?: string; taskId?: string; completedPomo?: boolean; startedAt?: number; planned?: number };
export type Task = { id: string; date: string; name: string; done: boolean; pomos: number; subject?: string; repeat?: string; series?: string; estimateMin?: number; completedAt?: string };
export type Mode = 'Pomodoro' | 'Stopwatch';

// order: bg, panel, surface, fg, muted, accent, secondary, green
export const themes: Record<string, string[]> = {
  AMOLED: ['#000000', '#101010', '#242424', '#eeeeee', '#888888', '#bb9af7', '#7aa2f7', '#9ece6a'],
  Catppuccin: ['#24273a', '#1e2030', '#363a4f', '#cad3f5', '#939ab7', '#c6a0f6', '#8aadf4', '#a6da95'],
  Graphite: ['#161616', '#1e1e1e', '#303030', '#e5e5e5', '#999999', '#dedede', '#888888', '#b5b5b5'],
  Midnight: ['#0d1422', '#151e30', '#243249', '#dce7fa', '#8497b3', '#7aa2f7', '#7dcfff', '#9ece6a'],
  Forest: ['#171f1b', '#202b25', '#344238', '#dce7d9', '#8c9f91', '#a3be8c', '#88b6aa', '#d5bd85'],
  Coffee: ['#211b18', '#2b2420', '#42352d', '#ebddcd', '#aa9585', '#d7ae85', '#bc8f79', '#b3b58b'],
  Paper: ['#f0ede6', '#faf8f3', '#e3ded4', '#39362f', '#82796b', '#8d694b', '#728d9a', '#81936b'],
  Crimson: ['#171215', '#21191e', '#392830', '#f0dfe5', '#aa8e99', '#e06c75', '#bd8ca8', '#d8ae89'],
};

export const subjectColors = ['#bb9af7', '#7aa2f7', '#9ece6a', '#e0af68', '#f7768e', '#7dcfff'];

export function stored<T>(key: string, initial: T) {
  const [v, set] = useState<T>(() => {
    try {
      return JSON.parse(getStored(key) || 'null') ?? initial;
    } catch {
      return initial;
    }
  });
  useEffect(() => {
    setStored(key, JSON.stringify(v));
  }, [key, v]);
  return [v, set] as const;
}

const pad = (n: number) => String(n).padStart(2, '0');

export const dayKey = (d = new Date()) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
export const parseDay = (s: string) => {
  const [y, m, d] = s.split('-').map(Number);
  return new Date(y, m - 1, d);
};
export const addDays = (d: Date, n: number) => {
  const x = new Date(d);
  x.setDate(x.getDate() + n);
  return x;
};
/** Monday of the week containing d */
export const weekStart = (d: Date) => addDays(d, -((d.getDay() + 6) % 7));

export const fmtDur = (s: number) => {
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  return h ? `${h}h ${m}m` : `${m}m`;
};

export const clock = (s: number) => {
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  return h ? `${h}:${pad(m)}:${pad(sec)}` : `${pad(m)}:${pad(sec)}`;
};

export const shortDate = (d: Date) => d.toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
