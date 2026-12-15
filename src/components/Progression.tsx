import {useEffect,useState} from 'react';
import {stored, dayKey, addDays, weekStart, parseDay, fmtDur, type Session, type Task} from '../lib';
const ranks=['Iron','Bronze','Silver','Gold','Platinum','Diamond','Ascendant','Immortal','Radiant'];
const pets=['🐈','🐧','🦕','🤖'];
const items=[{id:'bow',name:'Bow',icon:'🎀',cost:40},{id:'crown',name:'Crown',icon:'👑',cost:150},{id:'star',name:'Star',icon:'⭐',cost:80},{id:'scarf',name:'Scarf',icon:'🧣',cost:60},{id:'moon',name:'Moon badge',icon:'🌙',cost:100}];
items.push(...[
 ['glasses','Glasses','👓',120],['cap','Cap','🧢',180],['flower','Flower','🌸',220],['leaf','Leaf','🍀',280],['spark','Sparkles','✨',350],['gem','Gem','💎',500],['halo','Halo','😇',650],['rocket','Rocket','🚀',800],['planet','Planet','🪐',1000],['comet','Comet','☄️',1400],['dragon','Dragon emblem','🐉',2000],['galaxy','Galaxy','🌌',3000]
].map(([id,name,icon,cost])=>({id:String(id),name:String(name),icon:String(icon),cost:Number(cost)})));
const threshold=(l:number)=>100*(l-1)+25*(l-1)*(l-2);
// Binary search avoids rounding at level boundaries.
export function rankLevel(x:number){let l=1,h=2;while(threshold(h)<=x)h*=2;while(h-l>1){const m=Math.floor((l+h)/2);if(threshold(m)<=x)l=m;else h=m;}return l;}
type Goal={id:string;text:string;done:boolean};
type Props={sessions:Session[];tasks:Task[];subjects:string[];goals:number[];longGoals:Goal[];running:boolean;breaking:boolean};
type Reward={xp:number;day:string};
type Profile={rewards:Record<string,Reward>;pet:string;name:string;owned:string[];equipped:string;enabled:boolean;freezes?:string[];freezeBought?:number};
const initial:Profile={rewards:{},pet:'🐧',name:'Pip',owned:[],equipped:'',enabled:true};
export function useProgression({sessions,tasks,goals,longGoals}:Props){
 const [profile,setProfile]=stored<Profile>('progression-v1',initial);
 const [now,setNow]=useState(()=>new Date());
 useEffect(()=>{const id=setInterval(()=>setNow(new Date()),30000);return()=>clearInterval(id)},[]);
 const today=dayKey(now), monday=dayKey(weekStart(now));
 const daily:Record<string,number>={}, pomos:Record<string,number>={}, done:Record<string,number>={};
 for(const s of sessions){if(!Number.isFinite(s.seconds)||s.seconds<=0)continue;daily[s.date]=(daily[s.date]||0)+s.seconds;if(s.completedPomo)pomos[s.date]=(pomos[s.date]||0)+1;}
 for(const t of tasks)if(t.done&&t.completedAt)done[t.completedAt]=(done[t.completedAt]||0)+1;
 const seconds=Object.values(daily).reduce((a,b)=>a+b,0), totalPomos=Object.values(pomos).reduce((a,b)=>a+b,0);
 const weekSeconds=Object.entries(daily).filter(([d])=>d>=monday&&d<=today).reduce((a,[,v])=>a+v,0);
 const freezes=profile.freezes||[];
 const validDays=new Set([...Object.keys(daily).filter(k=>daily[k]>=60),...freezes]);
 let streak=0,longest=0;let d=parseDay(today);if(!validDays.has(today))d=addDays(d,-1);while(validDays.has(dayKey(d))){streak++;d=addDays(d,-1);}
 for(const k of validDays){if(validDays.has(dayKey(addDays(parseDay(k),-1))))continue;let n=0,x=parseDay(k);while(validDays.has(dayKey(x))){n++;x=addDays(x,1)}longest=Math.max(longest,n)}
 const yesterday=dayKey(addDays(parseDay(today),-1));
 const canFreeze=!validDays.has(yesterday)&&validDays.has(dayKey(addDays(parseDay(today),-2)));
 const metrics=(start:string,end:string)=>{const ss=sessions.filter(s=>s.date>=start&&s.date<=end&&s.seconds>0);return {minutes:Math.floor(ss.reduce((a,s)=>a+s.seconds,0)/60),pomos:ss.filter(s=>s.completedPomo).length,tasks:tasks.filter(t=>t.done&&t.completedAt&&t.completedAt>=start&&t.completedAt<=end).length,subjects:new Set(ss.filter(s=>s.subject).map(s=>s.subject)).size,days:new Set(ss.map(s=>s.date)).size,longest:Math.floor(Math.max(0,...ss.map(s=>s.seconds))/60)}};
 type Metric=keyof ReturnType<typeof metrics>;
 const templates=(weekly:boolean)=>{
 const specs:[Metric,string,number[]][] = weekly?[
 ['minutes','Study {n} minutes',[300,600,900,1200,1800]],['pomos','Complete {n} Pomodoros',[8,12,20,30,45]],['tasks','Finish {n} tasks',[3,5,8,12,20]],['days','Study on {n} days',[2,3,4,5,7]]]:[
 ['minutes','Study {n} minutes',[15,30,45,60,90,120,180,240]],['pomos','Complete {n} Pomodoros',[1,2,3,4,5,6,8,10]],['tasks','Finish {n} tasks',[1,2,3,4,5,6,8]],['longest','Record a session of {n} minutes',[15,20,25,30,45,60,90]]];
 return specs.flatMap(([metric,label,targets])=>targets.map((target,i)=>({metric,target,name:label.replace('{n}',String(target)),tier:i<2?0:i<4?1:i<6?2:3,id:metric+':'+target}))) };
 const pick=(weekly:boolean)=>{const period=weekly?monday:today,m=metrics(period,today),pool=templates(weekly);let seed=2166136261;for(const c of period+(weekly?'week':'day'))seed=Math.imul(seed^c.charCodeAt(0),16777619);const out:typeof pool=[];for(const tier of [0,1,weekly?2:((seed>>>0)%4===0?3:2)]){const eligible=pool.filter(q=>q.tier===tier&&!out.some(o=>o.metric===q.metric));const options=eligible.length?eligible:pool.filter(q=>q.tier===tier);seed=Math.imul(seed^seed>>>16,2246822507);out.push(options[(seed>>>0)%options.length])}return out.map(q=>({...q,id:'rotation:'+period+':'+(weekly?'w':'d')+':'+q.id,value:m[q.metric],xp:(weekly?[75,150,300,500]:[25,75,150,250])[q.tier],weekly}))};
 const quests=[...pick(false),...pick(true)];
 const achievements=[{id:'night',name:'Night Owl',icon:'🌙',value:sessions.filter(s=>s.startedAt!=null&&new Date(s.startedAt).getHours()>=22).length,target:10,unit:'count'},{id:'first',name:'First Steps',icon:'🌱',value:seconds,target:3600,unit:'time'},{id:'streak',name:'On Fire',icon:'🔥',value:longest,target:7,unit:'count'},{id:'centurion',name:'The Centurion',icon:'🏅',value:seconds,target:360000,unit:'time'},{id:'locked',name:'Locked In',icon:'🎯',value:totalPomos,target:100,unit:'count'},{id:'weapon',name:'Academic Weapon',icon:'🏆',value:seconds,target:3600000,unit:'time'}];
 const add=(prefix:string,icon:string,value:number,targets:number[],names:string[],unit='count')=>targets.forEach((target,i)=>achievements.push({id:prefix+target,name:names[i],icon,value,target,unit}));
 add('hours','⏳',seconds,[5,10,25,50,250,500,2000,5000].map(h=>h*3600),['Getting Started','Double Digits','Momentum','Half Century','Dedicated','Marathon','Master of Time','Timeless'],'time');
 add('streak','🔥',longest,[3,14,30,60,100,180,365],['Hat Trick','Fortnight','Month of Focus','Unstoppable','Century Streak','Half a Year','Year of Focus']);
 add('pomo','🍅',totalPomos,[1,10,25,50,250,500,1000,2500],['First Tomato','Tomato Farmer','Focus Rookie','Focus Regular','Focus Expert','Focus Machine','Tomato Empire','Pomodoro Legend']);
 add('task','✅',tasks.filter(t=>t.done).length,[1,10,25,50,100,250,500],['Checked Off','Task Rookie','Task Hunter','Task Master','Checklist Century','Execution Expert','Nothing Left']);
 add('days','📅',Object.keys(daily).filter(k=>daily[k]>=60).length,[10,30,100,365],['Showing Up','Regular','Persistent','365 Days']);
 add('subject','📚',new Set(sessions.filter(s=>s.seconds>0&&s.subject).map(s=>s.subject)).size,[2,3,5,10],['Curious','Versatile','Polymath','Renaissance']);
 add('goal','🎯',longGoals.filter(g=>g.done).length,[1,5,10],['Dream Achieved','Goal Getter','Visionary']);
 add('secret','❔',sessions.filter(s=>s.startedAt!=null&&new Date(s.startedAt).getHours()<6).length,[1,5,20],['Before Sunrise','Dawn Patrol','Early Bird']);
 const candidates:Record<string,Reward>={};const award=(id:string,xp:number,day=today)=>{candidates[id]={xp,day}};
 for(const t of tasks)if(t.done)award('task:'+t.id,15,t.completedAt||today);
 for(const g of longGoals)if(g.done)award('goal:'+g.id,300);
 if((daily[today]||0)>=Math.max(1,(goals[0]||35)/7)*3600)award('daily:'+today,50);
 if(weekSeconds>=Math.max(1,goals[0]||35)*3600)award('week:'+monday,200);
 for(const q of quests)if(q.value>=q.target)award('quest:'+q.id,q.xp);
 for(const n of [7,14,30,60,100,180,365])if(longest>=n)award('streak-milestone:'+n,n*5);
 for(const a of achievements)if(a.value>=a.target)award('achievement:'+a.id,0);
 const pending=Object.keys(candidates).filter(k=>!profile.rewards[k]);
 useEffect(()=>{if(pending.length)setProfile(p=>({...p,rewards:{...candidates,...p.rewards}}));},[pending.join('|')]);
 const rewards={...candidates,...profile.rewards};
 const xp=Math.floor(seconds/60)+totalPomos*10+Object.values(rewards).reduce((a,r)=>a+r.xp,0);
 const todayXP=Math.floor((daily[today]||0)/60)+(pomos[today]||0)*10+Object.values(rewards).filter(r=>r.day===today).reduce((a,r)=>a+r.xp,0);
 const lvl=rankLevel(xp),rank=ranks[Math.min(8,[10,20,30,40,50,70,90,100].filter(n=>lvl>=n).length)];
 const coins=Math.max(0,Math.floor(xp/10)-(profile.freezeBought||0)*100-items.filter(i=>profile.owned.includes(i.id)).reduce((a,i)=>a+i.cost,0));
 return {profile,setProfile,xp,todayXP,lvl,rank,coins,quests,achievements,rewards,streak,longest,canFreeze,seconds};
}
export type Game=ReturnType<typeof useProgression>;
function Bar({value,target}:{value:number;target:number}){return <progress max={Math.max(1,target)} value={Math.min(target,Math.max(0,value))}/>}
export function Companion({game,running,breaking}:{game:Game;running:boolean;breaking:boolean}){return <div className="game-pet-mini"><span>{game.profile.pet}{items.find(i=>i.id===game.profile.equipped)?.icon}</span><small>{game.profile.name} · {breaking?'Resting':running?'Studying with you':'Ready when you are'}</small></div>}
export function Progression({game:g,props:p}:{game:Game;props:Props}){const {profile,setProfile}=g;const [filter,setFilter]=useState('all');return <div className="game-scroll"><div className="game-intro"><div><small>YOUR STUDY JOURNEY</small><h1>Progression</h1><p>Every minute counts. No penalties for taking a day off.</p></div><label><input type="checkbox" checked={profile.enabled} onChange={e=>setProfile(x=>({...x,enabled:e.target.checked}))}/> Show companion in focus mode</label></div><div className="game-grid">
<section className="game-card game-hero"><small>LEVEL {g.lvl} · {g.rank.toUpperCase()}</small><h2>{g.rank} scholar</h2><Bar value={g.xp-threshold(g.lvl)} target={threshold(g.lvl+1)-threshold(g.lvl)}/><small>{threshold(g.lvl+1)-g.xp} XP to next level</small><div className="game-stats"><div><strong>{g.xp.toLocaleString()}</strong><small>Lifetime XP</small></div><div><strong>+{g.todayXP}</strong><small>Today XP</small></div><div><strong>{g.streak}</strong><small>Day streak · best {g.longest}</small></div><div><strong>{g.coins}</strong><small>Coins</small></div></div><small>Prestige {Math.max(0,Math.floor((g.lvl-100)/25)+1)} · first prestige at level 100, then every 25 levels</small><button disabled={!g.canFreeze||g.coins<100} onClick={()=>setProfile(x=>({...x,freezes:[...(x.freezes||[]),dayKey(addDays(new Date(),-1))],freezeBought:(x.freezeBought||0)+1}))}>Restore yesterday’s streak · 100 coins</button><small>Only repairs one missed day immediately after a study day. No study XP is awarded.</small></section>
<section className="game-card"><h2>Companion</h2><Companion game={g} running={p.running} breaking={p.breaking}/><div className="game-picks">{pets.map(pet=><button key={pet} aria-pressed={profile.pet===pet} onClick={()=>setProfile(x=>({...x,pet}))}>{pet}</button>)}</div><label>Pet name <input maxLength={24} value={profile.name} onChange={e=>setProfile(x=>({...x,name:e.target.value}))}/></label><small>Companion level {g.lvl} · grows with your study XP</small></section>
<section className="game-card"><h2>Daily & weekly quests</h2>{[false,true].map(weekly=><div className="game-quest-group" key={String(weekly)}><h3>{weekly?"Weekly · resets Monday":"Daily · resets midnight"}</h3>{g.quests.filter(q=>q.weekly===weekly).map(q=><div className="game-line" key={q.id}><div><strong>{q.name} · { ["Easy","Medium","Hard","Legendary"][q.tier]}</strong><small>{Math.min(q.value,q.target)}/{q.target} · {g.rewards['quest:'+q.id]?'Reward earned':`+${q.xp} XP`}</small></div><Bar value={q.value} target={q.target}/></div>)}</div>)}</section>
<section className="game-card"><h2>Achievements · {g.achievements.filter(a=>g.rewards['achievement:'+a.id]).length}/{g.achievements.length}</h2><select value={filter} onChange={e=>setFilter(e.target.value)}><option value="all">All achievements</option><option value="unlocked">Unlocked</option><option value="locked">Locked</option></select><div className="game-achievements">{g.achievements.filter(a=>filter==='all'||(filter==='unlocked')===!!g.rewards['achievement:'+a.id]).map(a=>{const unlocked=!!g.rewards['achievement:'+a.id],hidden=a.id.startsWith('secret')&&!unlocked;return <div className="game-line" key={a.id}><div><strong>{a.icon} {hidden?'Secret achievement':a.name}</strong><small>{unlocked?'Unlocked':hidden?'Keep exploring':a.unit==='time'?`${fmtDur(a.value)} / ${fmtDur(a.target)}`:`${a.value}/${a.target}`}</small></div>{!hidden&&<Bar value={unlocked?a.target:a.value} target={a.target}/>}</div>})}</div></section>
<section className="game-card"><h2>Subject mastery</h2><small>Study investment, not a measure of skill.</small>{p.subjects.map(s=>{const sec=p.sessions.filter(x=>x.subject===s).reduce((a,x)=>a+x.seconds,0),xp=Math.floor(sec/60),l=rankLevel(xp);return <div className="game-line" key={s}><div><strong>{s}</strong><small>Level {l} · {fmtDur(sec)}</small></div><Bar value={xp-threshold(l)} target={threshold(l+1)-threshold(l)}/></div>})}{!p.subjects.length&&<small>Add a subject to start.</small>}</section>
<section className="game-card"><h2>Cosmetic shop · {g.coins} coins</h2><small>Earn one coin per 10 XP. No real money.</small><div className="game-shop">{items.map(i=><button key={i.id} disabled={!profile.owned.includes(i.id)&&g.coins<i.cost} onClick={()=>setProfile(x=>x.owned.includes(i.id)?{...x,equipped:x.equipped===i.id?'':i.id}:{...x,owned:[...x.owned,i.id],equipped:i.id})}><span>{i.icon}</span><strong>{i.name}</strong><small>{profile.equipped===i.id?'Unequip':profile.owned.includes(i.id)?'Equip':`${i.cost} coins`}</small></button>)}</div></section>
</div><small className="game-foot">XP: 1/minute, 10/Pomodoro, 15/task, 50/daily goal, 200/weekly goal, 300/long-term goal. Existing study history counts. Daily goal is weekly target ÷ 7. Rewards are granted once per record or period.</small></div>}
