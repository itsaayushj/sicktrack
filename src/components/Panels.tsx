import React, { useState } from 'react';
import { fmtDur, subjectColors } from '../lib';
import { Chart as ChartIcon, Plus } from './Icons';
import { Chart } from './Chart';
import { Menu } from './Menu';
import type { EChartsOption } from 'echarts';

export function SubjectsPanel({subjects,selected,setSelected,locked,todayBySubject,todayTotal,openAnalytics,colors,onEdit,onArchive,allSubjects}: {subjects:string[];selected:string;setSelected:(s:string)=>void;locked:boolean;todayBySubject:(s:string)=>number;todayTotal:number;openAnalytics:()=>void;colors:Record<string,string>;onEdit:(old:string,name:string,color:string)=>void;onArchive:(s:string)=>void;allSubjects:string[];addSubject:(s:string)=>void}) {
const [editing,setEditing]=useState<string|null>(null);const [name,setName]=useState('');const [color,setColor]=useState(subjectColors[0]);const [error,setError]=useState('');const open=(s:string)=>{setEditing(s);setName(s);setColor(colors[s]||subjectColors[Math.max(0,subjects.indexOf(s))%subjectColors.length]);setError('')};return <section className="subjects"><h2>Subjects</h2><div className="sublist">{subjects.map((s,i)=><div className="row" key={s}><button className={'subject '+(selected===s?'active':'')} onClick={()=>setSelected(s)}><i style={{background:colors[s]||subjectColors[i%subjectColors.length]}}/><span>{s}</span><small>{fmtDur(todayBySubject(s))}</small></button><button disabled={locked} aria-label={'Edit '+s} onClick={()=>open(s)}>⋯</button></div>)}<button className="ghost-add" disabled={locked} onClick={()=>open('')}>+ Add subject</button></div><div className="bottom"><small>Studied today</small><h1>{fmtDur(todayTotal)}</h1><button className="wide" onClick={openAnalytics}><ChartIcon/> Detailed analytics</button></div>{editing!==null&&<div className="modal-backdrop" onClick={()=>setEditing(null)}><form className="modal" role="dialog" aria-modal="true" onClick={e=>e.stopPropagation()} onSubmit={e=>{e.preventDefault();const n=name.trim();if(!n||allSubjects.some(x=>x!==editing&&x.toLowerCase()===n.toLowerCase())){setError('Enter a unique subject name');return}onEdit(editing,n,color);setEditing(null)}}><h2>{editing?'Edit':'Create'} subject</h2><input autoFocus value={name} onChange={e=>setName(e.target.value)} placeholder="Subject name"/><label>Subject color <input type="color" value={color} onChange={e=>setColor(e.target.value)}/></label><div className="row">{subjectColors.map(c=><button type="button" key={c} style={{background:c,width:26,height:26}} onClick={()=>setColor(c)} aria-label={c}/>)}</div><small>{error}</small><div className="row">{editing&&<button type="button" onClick={()=>{onArchive(editing);setEditing(null)}}>Archive</button>}<button type="button" onClick={()=>setEditing(null)}>Cancel</button><button>Save</button></div></form></div>}</section>}

export function WeekPanel({ weeksBack, setWeeksBack, options, total, previous, range, option, onCollapse }: {
  weeksBack: number;
  setWeeksBack: (n: number) => void;
  options: { value: number; label: string }[];
  total: number;
  previous: number;
  range: string;
  option: EChartsOption;
  onCollapse:()=>void;
}) {
  const delta = previous ? Math.round(((total - previous) / previous) * 100) : null;
  return (
    <section className="week">
      <div className="heading">
        <h2>Weekly performance</h2>
        <div className="row week-actions"><Menu label="Week" value={weeksBack} onChange={setWeeksBack} options={options} /><button type="button" className="week-collapse" title="Collapse statistics" aria-label="Collapse statistics" onClick={onCollapse}>»</button></div>
      </div>
      <div className="big">
        <h1>{fmtDur(total)}</h1>
        <small>{range}{delta === null ? ' · no earlier week to compare' : <> · <b className={delta >= 0 ? 'up' : 'down'}>{delta >= 0 ? '+' : ''}{delta}%</b> vs same point last week</>}</small>
      </div>
      <Chart option={option} />
    </section>
  );
}

export function GoalsPanel({ goals, setGoals, week, month, daily }: {
  goals: number[];
  setGoals: (g: number[]) => void;
  week: number;
  month: number;
  daily:number;
}) {
  return (
    <section className="goals">
      <h2>Study goals</h2>
      {[['Weekly', week], ['Monthly', month], ['Daily', daily]].map(([n, v], i) => (
        <div className="goal" key={n as string}>
          <div className="heading">
            <span>{n}</span>
            <small>{fmtDur(v as number)} / <input aria-label={n + ' goal hours'} type="number" min="1" value={goals[i] ?? 4} onChange={e => setGoals([goals[0],goals[1],goals[2]??4].map((g, j) => (j === i ? Math.max(1, +e.target.value || 1) : g)))} />h · {Math.round((v as number)/((goals[i]??4)*36))}%</small>
          </div>
          <div className="bar"><i style={{ width: `${Math.min(100, ((v as number) / ((goals[i]??4) * 3600)) * 100)}%` }} /></div>
        </div>
      ))}
    </section>
  );
}
