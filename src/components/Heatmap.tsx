import React, { useMemo, useRef, useState } from 'react';
import { dayKey, fmtDur, parseDay } from '../lib';
import { Menu } from './Menu';

const CELL = 10;
const GAP = 2.5;
const P = CELL + GAP;
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
const ROW_LABELS: Record<number, string> = { 0: 'Mon', 2: 'Wed', 4: 'Fri' };

// 0 = nothing, then <1h, <2h, <4h, 4h+
const level = (s: number) => (s <= 0 ? 0 : s < 3600 ? 1 : s < 7200 ? 2 : s < 14400 ? 3 : 4);

export function Heatmap({ year, years, setYear, byDay }: {
  year: number;
  years: number[];
  setYear: (y: number) => void;
  byDay: Map<string, number>;
}) {
  const today = dayKey();
  const wrap = useRef<HTMLDivElement>(null);
  const [tip, setTip] = useState<{ x: number; y: number; text: string } | null>(null);

  const { cells, cols, months } = useMemo(() => {
    const jan1 = new Date(year, 0, 1);
    const lead = (jan1.getDay() + 6) % 7; // weeks start on Monday
    const n = Math.round((new Date(year + 1, 0, 1).getTime() - jan1.getTime()) / 864e5);
    const cells = Array.from({ length: n }, (_, i) => ({
      key: dayKey(new Date(year, 0, 1 + i)),
      col: Math.floor((i + lead) / 7),
      row: (i + lead) % 7,
    }));
    const months: { name: string; col: number }[] = [];
    for (let m = 0; m < 12; m++) {
      const i = Math.round((new Date(year, m, 1).getTime() - jan1.getTime()) / 864e5);
      const col = Math.floor((i + lead) / 7);
      if (!months.length || col - months[months.length - 1].col >= 3) months.push({ name: MONTHS[m], col });
    }
    return { cells, cols: Math.ceil((n + lead) / 7), months };
  }, [year]);

  const W = cols * P - GAP;
  const H = 7 * P - GAP;

  let total = 0;
  let active = 0;
  for (const c of cells) {
    const s = byDay.get(c.key) || 0;
    total += s;
    if (s > 0) active++;
  }

  const show = (e: React.MouseEvent<SVGRectElement>, key: string) => {
    const r = e.currentTarget.getBoundingClientRect();
    const w = wrap.current!.getBoundingClientRect();
    const s = byDay.get(key) || 0;
    const date = parseDay(key).toLocaleDateString(undefined, { weekday: 'short', month: 'short', day: 'numeric', year: 'numeric' });
    setTip({
      x: Math.min(Math.max(r.left - w.left + r.width / 2, 80), w.width - 80),
      y: r.top - w.top,
      text: s ? `${fmtDur(s)} · ${date}` : `No study · ${date}`,
    });
  };

  return (
    <section className="consistency">
      <div className="heading">
        <h2>Consistency</h2>
        <Menu label="Year" value={year} onChange={setYear} options={years.map(y => ({ value: y, label: String(y) }))} />
      </div>
      <small className="stat">{total ? fmtDur(total) : 'Nothing logged'} in {year} · {active} active {active === 1 ? 'day' : 'days'}</small>

      <div className="heat" ref={wrap} onMouseLeave={() => setTip(null)}>
        <div className="heat-months">
          {months.map(m => <span key={m.name} style={{ left: `${(m.col * P) / W * 100}%` }}>{m.name}</span>)}
        </div>
        <div className="heat-days">
          {Object.entries(ROW_LABELS).map(([r, name]) => (
            <span key={name} style={{ top: `${((+r * P + CELL / 2) / H) * 100}%` }}>{name}</span>
          ))}
        </div>
        <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label={`Study heatmap for ${year}`}>
          {cells.map(c => {
            const s = byDay.get(c.key) || 0;
            return (
              <rect
                key={c.key}
                x={c.col * P}
                y={c.row * P}
                width={CELL}
                height={CELL}
                rx={2.2}
                className={'l' + level(s) + (c.key > today ? ' future' : '') + (c.key === today ? ' today' : '')}
                onMouseEnter={e => show(e, c.key)}
              />
            );
          })}
        </svg>
        {tip && <div className="tip" style={{ left: tip.x, top: tip.y }}>{tip.text}</div>}
      </div>

      <div className="legend">
        <small>Less</small>
        {[0, 1, 2, 3, 4].map(l => <i key={l} className={'l' + l} />)}
        <small>More</small>
      </div>
    </section>
  );
}
