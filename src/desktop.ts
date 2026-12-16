import {invoke} from '@tauri-apps/api/core';
import {listen} from '@tauri-apps/api/event';
import {desktop,getStored,quitDesktop,applyPendingSync,syncTimerBusy} from './storage';
export function timerAlert(phase:string){if(!desktop)return;void invoke('timer_alert',{phase,sound:getStored('desktop-sound')!=='false',notification:getStored('desktop-alerts')!=='false'}).catch(console.error);}
export function setupDesktop(){if(desktop)startAutoApply();if(desktop)void listen("sync-apply-pending",()=>{void applyPendingSync().catch(e=>window.alert(String(e)));}).catch(console.error);if(desktop)void listen('desktop-quit',()=>{void quitDesktop().catch(e=>window.alert(String(e)));}).catch(console.error);}

// Opt-in idle checkpoint; never merge behind a mounted React cache.
let autoStatus='Disabled';
export function autoApplyStatus(){return autoStatus;}
function startAutoApply(){
 let lastActivity=Date.now(), busy=false;
 const activity=()=>{lastActivity=Date.now();};
 for(const event of ['pointerdown','keydown','input','wheel','pointermove','focusin'])window.addEventListener(event,activity,true);
 const poll=async()=>{
  if(busy)return;
  if(getStored('sync-auto-apply')!=='true'){autoStatus='Disabled';return;}
  busy=true;
  try{
   if(!await invoke<boolean>('sync_live_enabled')){autoStatus='Live sync disabled';return;}
   const pending=await invoke<number>('sync_pending_count');
   if(!pending){autoStatus='Up to date';return;}
   if(syncTimerBusy()){autoStatus='Waiting for timer reset';return;}
   if(Date.now()-lastActivity<30000 || document.activeElement?.matches('input,textarea,select,[contenteditable=true]') || document.querySelector('[role=dialog],dialog[open]')){autoStatus='Waiting for idle window';return;}
   autoStatus='Applying incoming changes';
   await applyPendingSync();
  }catch(e){autoStatus='Auto apply failed: '+String(e);lastActivity=Date.now();}
  finally{busy=false;}
 };
 window.setInterval(()=>void poll(),5000);
}
