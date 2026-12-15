import {timerAlert} from '../desktop';
import {getStored,setStored} from '../storage';
import { useEffect, useReducer, useRef, useState } from 'react';
import { dayKey, type Mode } from '../lib';
export type Phase = 'Focus' | 'Break';
interface Options { subject:string; taskId?:string; mode:Mode; focusMin:number; restMin:number; overtime:boolean; breakOvertime:boolean; onSession:(subject:string,seconds:number,id:string,taskId?:string,completedPomo?:boolean,date?:string,startedAt?:number,planned?:number)=>void; onBreak?:(id:string,date:string,seconds:number,planned?:number,startedAt?:number)=>void }
type State={alerted?:boolean;phase:Phase;elapsed:number;saved:number;running:boolean;id:string;subject?:string;taskId?:string;date?:string;anchor?:number;completed?:boolean;startedAt?:number;planned?:number};
const key='timer-state-v4';
function fresh():State{return {phase:'Focus',elapsed:0,saved:0,running:false,id:crypto.randomUUID(),alerted:false,completed:false,anchor:undefined,subject:undefined,taskId:undefined,date:undefined,startedAt:undefined,planned:undefined}}
function load():State{try{return JSON.parse(getStored(key)||'null')||fresh()}catch{return fresh()}}
export function useTimer(options:Options){
 const opts=useRef(options);opts.current=options;
 const [initial]=useState(load);const s=useRef(initial);
 const [recovery,setRecovery]=useState(()=>initial.running&&initial.phase==='Focus'&&initial.elapsed+Math.max(0,Math.floor((Date.now()-(initial.anchor||Date.now()))/1000))>=7200);
 const [,render]=useReducer((x:number)=>x+1,0);
 const persist=()=>setStored(key,JSON.stringify(s.current));
 const target=()=> (s.current.phase==='Focus'?opts.current.focusMin:opts.current.restMin)*60;
 const sync=()=>{const t=s.current;if(!t.running)return;const now=Date.now();const delta=Math.max(0,Math.floor((now-(t.anchor||now))/1000));t.elapsed+=delta;t.anchor=(t.anchor||now)+delta*1000;};
 const commit=()=>{const t=s.current;if(t.phase==='Focus'&&t.elapsed>0&&(t.subject||opts.current.subject)){opts.current.onSession(t.subject||opts.current.subject,t.elapsed,t.id,t.taskId,!!t.completed,t.date||dayKey(),t.startedAt,t.planned);}else if(t.phase==='Break'&&t.elapsed>0){opts.current.onBreak?.(t.id,t.date||dayKey(),t.elapsed,t.planned,t.startedAt);}t.saved=t.elapsed;};
 const mark=()=>{const t=s.current;if(opts.current.mode==='Pomodoro'&&t.phase==='Focus'&&t.elapsed>=target())t.completed=true;};
 const next=()=>{const t=s.current;commit();Object.assign(t,{phase:t.phase==='Focus'?'Break':'Focus',elapsed:0,saved:0,running:false,id:crypto.randomUUID(),anchor:undefined,completed:false,alerted:false,startedAt:undefined,planned:undefined,date:undefined});};
 const tick=()=>{const t=s.current;if(!t.running)return;const was=t.completed;sync();mark();if(opts.current.mode==='Pomodoro'&&t.elapsed>=target()&&!t.alerted){t.alerted=true;timerAlert(t.phase);}if(opts.current.mode==='Pomodoro'&&t.elapsed>=target()&&(t.phase==='Break'?!opts.current.breakOvertime:!opts.current.overtime)){t.elapsed=target();next();}else if(!was&&t.completed){commit();}persist();render();};
 useEffect(()=>{tick();const id=setInterval(tick,250);const wake=()=>tick();window.addEventListener('pageshow',wake);document.addEventListener('visibilitychange',wake);return()=>{clearInterval(id);window.removeEventListener('pageshow',wake);document.removeEventListener('visibilitychange',wake)}},[]);
 const stop=()=>{sync();mark();commit();s.current.running=false;s.current.anchor=undefined;};
 return {phase:s.current.phase,elapsed:s.current.elapsed,running:s.current.running,live:s.current.phase==='Focus'?Math.max(0,s.current.elapsed-s.current.saved):0,recovery,
 resolveRecovery(action:'continue'|'save'|'discard',seconds?:number){sync();const t=s.current;if(action==='save'){t.elapsed=Math.max(0,Math.floor(seconds??t.elapsed));t.completed=opts.current.mode==='Pomodoro'&&t.elapsed>=target();commit();if(!t.elapsed)opts.current.onSession(t.subject||opts.current.subject,0,t.id,t.taskId,false,t.date);Object.assign(t,fresh());}else if(action==='discard'){opts.current.onSession(t.subject||opts.current.subject,0,t.id,t.taskId,false,t.date);Object.assign(t,fresh());}setRecovery(false);persist();render();},
 toggle(){const t=s.current;if(t.running)stop();else{if(!t.elapsed){t.subject=opts.current.subject;t.taskId=opts.current.taskId;t.date=dayKey();t.startedAt=Date.now();t.planned=opts.current.mode==='Pomodoro'?target():undefined;}t.anchor=Date.now();t.running=true;}persist();render();},
 reset(toFocus=false){stop();const phase=toFocus?'Focus':s.current.phase;Object.assign(s.current,fresh(),{phase});persist();render();},
 skip(){sync();mark();next();persist();render();},
 startFor(subject:string,taskId?:string){const t=s.current;if(t.phase==='Focus'&&t.subject===subject&&t.taskId===taskId&&(t.elapsed>0||t.running)){if(!t.running){t.anchor=Date.now();t.running=true;}}else{stop();Object.assign(t,fresh(),{running:true,subject,taskId,date:dayKey(),anchor:Date.now(),startedAt:Date.now(),planned:opts.current.mode==='Pomodoro'?opts.current.focusMin*60:undefined});}persist();render();}
 };
}
