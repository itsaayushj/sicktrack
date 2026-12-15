import React, { useRef, useState, useEffect } from 'react';
import { addDays, dayKey, fmtDur, parseDay, Task } from '../lib';
import { Calendar, Close, Plus, Play } from './Icons';

const WD = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];

export function TaskPanel({ tasks, setTasks, focus, rest, subjects, onStart, activeTask, taskStats }: {
  tasks: Task[];
  onStart:(t:Task)=>void;
  activeTask:string;
  taskStats:(id:string)=>{seconds:number;completed:number};
  subjects:string[];
  setTasks: (t: Task[]) => void;
  focus: number;
  rest: number;
}) {
  const today = dayKey();
  const [date, setDate] = useState(today);
  const [direction, setDirection] = useState<'forward' | 'backward' | ''>('');
  const chooseDate = (next: string) => {
    if (next === date) return;
    setDirection(next > date ? 'forward' : 'backward');
    setDate(next);
  };
  const [name, setName] = useState('');
  const [subject,setSubject]=useState('');const [repeat,setRepeat]=useState('none');
  useEffect(()=>{const next=tasks.map(t=>!t.done&&t.date<today&&(!t.repeat||t.repeat==='none')?{...t,date:today}:t);for(const t of tasks){if(t.repeat&&t.repeat!=='none'&&t.date<today){const series=t.series||t.id;const step=t.repeat==='daily'?1:7;let d=addDays(parseDay(t.date),step);while(dayKey(d)<=today){const k=dayKey(d);if(!next.some(x=>(x.series||x.id)===series&&x.date===k))next.push({...t,id:crypto.randomUUID(),series,date:k,done:false,completedAt:undefined});d=addDays(d,step)}}}if(JSON.stringify(next)!==JSON.stringify(tasks))setTasks(next)},[today,tasks]);
  const [pomos, setPomos] = useState(1);
  const picker = useRef<HTMLInputElement>(null);

  const center = parseDay(date);
  const strip = [-3, -2, -1, 0, 1, 2, 3].map(n => addDays(center, n));
  const hasTasks = new Set(tasks.map(t => t.date));
  const list = tasks.filter(t => t.date === date);
  const remaining = list.filter(t => !t.done).reduce((a, t) => a + Math.max(0,t.pomos-taskStats(t.id).completed), 0);
  const minutes = remaining * focus + Math.max(0, remaining - 1) * rest;

  const label = date === today ? 'Today' : date === dayKey(addDays(new Date(), -1)) ? 'Yesterday' : date === dayKey(addDays(new Date(), 1)) ? 'Tomorrow' : parseDay(date).toLocaleDateString(undefined, { weekday: 'long', month: 'short', day: 'numeric' });

  const add = (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) return;
    const normalized=name.trim().replace(/\s+/g,' ');
    const match=tasks.find(t=>t.date===date&&!t.done&&t.name.trim().replace(/\s+/g,' ').toLowerCase()===normalized.toLowerCase()&&(t.subject||'')===subject&&(t.repeat||'none')===repeat);
    setTasks(match?tasks.map(t=>t.id===match.id?{...t,pomos:t.pomos+pomos}:t):[...tasks,{id:crypto.randomUUID(),date,name:normalized,done:false,pomos,subject,repeat,estimateMin:focus}]);
    setName('');setPomos(1);
  };

  const openPicker = () => {
    const el = picker.current;
    if (!el) return;
    try { el.showPicker(); } catch { el.click(); }
  };

  return (
    <section className="todo">
      <div className="heading">
        <h2>Tasks <small>· {label}</small></h2>
        <div className="row">
          {date !== today && <button className="chip" onClick={() => chooseDate(today)}>Today</button>}
          <button className="icon" onClick={openPicker} aria-label="Pick a date" title="Pick a date"><Calendar /></button>
          <input ref={picker} className="hidden-date" type="date" tabIndex={-1} aria-hidden="true" value={date} onChange={e => e.target.value && chooseDate(e.target.value)} />
        </div>
      </div>

      <div className={`strip ${direction}`} role="group" aria-label="Choose day">
        {strip.map(d => {
          const k = dayKey(d);
          return (
            <button key={strip.indexOf(d)} className={(k === date ? 'sel ' : '') + (k === today ? 'now ' : '') + (hasTasks.has(k) ? 'has' : '')} onClick={() => chooseDate(k)} aria-pressed={k === date} aria-label={d.toDateString()}>
              <span className="strip-label" key={k}>
                <small>{WD[d.getDay()]}</small>
                <b>{d.getDate()}</b>
              </span>
            </button>
          );
        })}
      </div>

      <div className="tasklist">
        {list.length === 0 && <p className="empty">Nothing planned for this day.</p>}
        {list.map(t => (
          <div className={"task "+(activeTask===t.id?"active-task":"")} key={t.id}>
            <input type="checkbox" checked={t.done} onChange={() => setTasks(tasks.map(x => (x.id === t.id ? { ...x, done: !x.done, completedAt: x.done?undefined:dayKey() } : x)))} aria-label={`Mark ${t.name} done`} />
            <span className={t.done ? 'done' : ''}>{t.name}{t.subject?` · ${t.subject}`:''}</span>
            <label className="task-estimate"><small>{taskStats(t.id).completed}/</small><input type="number" min="1" max="9999" aria-label={`Pomodoros for ${t.name}`} value={t.pomos} onChange={e=>setTasks(tasks.map(x=>x.id===t.id?{...x,pomos:Math.max(1,Math.min(9999,Math.floor(+e.target.value||1)))}:x))}/></label>
            <small className="task-time" title="Actual study time">{fmtDur(taskStats(t.id).seconds)}</small>
            <button className="icon quiet task-play" disabled={!t.subject||!subjects.includes(t.subject)||t.done} title={t.subject?'Start task':'Assign a subject to start'} aria-label={'Start '+t.name} onClick={()=>onStart(t)}><Play/></button>
            <button className="icon quiet" disabled={activeTask===t.id} onClick={() => setTasks(tasks.filter(x => x.id !== t.id))} aria-label={`Delete ${t.name}`}><Close /></button>
          </div>
        ))}
      </div>

      <form onSubmit={add}>
        <input placeholder="Add a task" value={name} onChange={e => setName(e.target.value)} />
        <input className="num" aria-label="Estimated pomodoros" title="Estimated pomodoros" type="number" min="1" max="99" value={pomos} onChange={e => setPomos(Math.max(1, +e.target.value || 1))} />
        <button className="icon filled" aria-label="Add task"><Plus /></button>
      </form>
      <div className="row task-options"><select aria-label="Task subject" value={subject} onChange={e=>setSubject(e.target.value)}><option value="">No subject</option>{subjects.map(s=><option key={s}>{s}</option>)}</select><select aria-label="Repeat task" value={repeat} onChange={e=>setRepeat(e.target.value)}><option value="none">Once</option><option value="daily">Daily</option><option value="weekly">Weekly</option></select></div><small className="foot">
        {remaining ? `${remaining} pomos left · ${fmtDur(minutes * 60)}` : 'All clear'}
        {date === today && remaining > 0 ? ` · done by ${new Date(Date.now() + minutes * 60000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}` : ''}
      </small>
    </section>
  );
}
