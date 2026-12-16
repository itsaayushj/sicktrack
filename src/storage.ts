import { invoke, isTauri } from '@tauri-apps/api/core';
const keys=['progression-v1','theme','subjects','sessions','break-history-v5','tasks','subject-custom-colors','archived-subjects','long-goals','goals','focus','rest','pomodoro-overtime','break-overtime','selected-subject','timer-mode','active-task-v42','layout-v1','timer-state-v4','interface-scale','desktop-alerts','desktop-sound','sync-auto-apply'];
type Data=Record<string,string>;
let cache:Data={}; let queue=Promise.resolve(); let failure=''; let replacing=false;
export const desktop=isTauri();
function report(e:unknown){failure=String(e);window.dispatchEvent(new CustomEvent('storage-error',{detail:failure}));}
export async function initStorage(){const legacy:Data={};for(const k of keys){const v=localStorage.getItem(k);if(v!==null)legacy[k]=v;}cache=desktop?await invoke<Data>('storage_load',{legacy}):legacy;}
export function getStored(k:string){return cache[k]??null;}
export function setStored(k:string,v:string){if(replacing||cache[k]===v)return;cache[k]=v;if(desktop){queue=queue.then(()=>invoke<void>('storage_set',{key:k,value:v})).catch(report);}else localStorage.setItem(k,v);}
export function exportData(){const blob=new Blob([JSON.stringify({format:'sicktrack-v1',data:cache},null,2)],{type:'application/json'});const url=URL.createObjectURL(blob);const a=document.createElement('a');a.href=url;a.download=`sicktrack-${new Date().toISOString().slice(0,10)}.json`;a.click();setTimeout(()=>URL.revokeObjectURL(url),1000);}
export async function importData(file:File){const raw=JSON.parse(await file.text());const data=raw.format==='sicktrack-v1'?raw.data:raw;if(!data||typeof data!=='object'||Array.isArray(data))throw Error('Invalid backup');const clean:Data={};for(const [k,v] of Object.entries(data)){if(!keys.includes(k)||typeof v!=='string')throw Error('Invalid backup key or value: '+k);const parsed=JSON.parse(v);if(['subjects','sessions','tasks','goals','break-history-v5','archived-subjects','long-goals'].includes(k)&&!Array.isArray(parsed))throw Error('Invalid list: '+k);clean[k]=v;}if(!Object.keys(clean).length)throw Error('Empty backup');delete clean['timer-state-v4'];replacing=true;try{await queue;if(desktop)await invoke('storage_replace',{data:clean});else{for(const k of keys)localStorage.removeItem(k);for(const [k,v] of Object.entries(clean))localStorage.setItem(k,v);}location.reload();}catch(e){replacing=false;throw e;}}
export function applyZoom(n:number){if(desktop)invoke('interface_zoom',{scale:n/100}).catch(report);else document.documentElement.style.zoom=String(n/100);}

export async function quitDesktop(){await queue; if(failure) throw Error(failure); await invoke("quit_app");}

// Manual checkpoint: freeze UI, flush writes, apply atomically, then reload cache.
export function syncTimerBusy(){
 try {const timer=JSON.parse(getStored('timer-state-v4')||'null');return !!(timer?.running || (timer?.elapsed||0)>0);}catch{return true;}
}
export async function applyPendingSync(){
 if(replacing)return;
 if(syncTimerBusy())throw Error('Finish and reset your timer before applying sync.');
 replacing=true;
 const root=document.getElementById('root');if(root)root.inert=true;
 const cover=document.createElement('div');
 cover.style.cssText='position:fixed;inset:0;z-index:2147483647;background:#171717;color:white;display:grid;place-items:center';
 cover.textContent='Applying pending sync…';document.body.appendChild(cover);
 const block=(e:Event)=>{e.preventDefault();e.stopImmediatePropagation();};
 window.addEventListener('keydown',block,true);window.addEventListener('pointerdown',block,true);
 try{await queue;if(failure)throw Error(failure);await invoke('sync_apply_pending');location.reload();}
 catch(e){replacing=false;if(root)root.inert=false;cover.remove();window.removeEventListener('keydown',block,true);window.removeEventListener('pointerdown',block,true);throw e;}
}
