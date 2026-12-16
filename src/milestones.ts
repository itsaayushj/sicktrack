import {dayKey, type Session} from './lib';
export type Milestone = {id:string;text:string;done:boolean;kind?:'check'|'counter'|'hours';target?:number;unit?:string;subject?:string;created?:string;historical?:boolean;deadline?:string;pace?:number;initial?:number;finishedAt?:string;finishedProgress?:number;events?:{id:string;date:string;delta:number}[]};
export const days=(a:string,b:string)=>Math.round((Date.parse(b)-Date.parse(a))/86400000);
export function metrics(g:Milestone,sessions:Session[],today=dayKey()){
 const start=g.created||today;
 const rows=sessions.filter(s=>s.seconds>0&&s.date<=today&&(!g.subject||s.subject===g.subject)&&(g.historical||s.date>=start));
 const events=g.events||[];
 const liveCurrent=g.kind==='hours'?rows.reduce((n,s)=>n+s.seconds/3600,0):Math.max(0,(g.initial||0)+events.reduce((n,e)=>n+e.delta,0));
 const current=g.finishedAt&&g.finishedProgress!==undefined?g.finishedProgress:liveCurrent;
 const target=g.target||1;
 const first=g.kind==='hours'&&g.historical?rows.reduce((d,s)=>s.date<d?s.date:d,start):start;
 const earned=g.kind==='hours'?current:Math.max(0,events.reduce((n,e)=>n+e.delta,0));
 const actual=earned/Math.max(1,days(first,today)+1);
 const pace=actual||g.pace||0;
 const remaining=Math.max(0,target-current), eta=remaining===0?0:pace>0?Math.ceil(remaining/pace):Infinity;
 const date=new Date(Date.parse(today)+eta*86400000);
 return {current,target,remaining,pace,actual,eta,date:Number.isFinite(date.getTime())?date.toISOString().split('T')[0]:null,done:current>=target};
}
export function effectiveMilestones(goals:Milestone[],sessions:Session[]){return goals.map(g=>g.kind==='hours'||g.kind==='counter'?{...g,done:metrics(g,sessions).done}:g);}
