import {invoke} from '@tauri-apps/api/core';
import {listen} from '@tauri-apps/api/event';
import {desktop,getStored,quitDesktop} from './storage';
export function timerAlert(phase:string){if(!desktop)return;void invoke('timer_alert',{phase,sound:getStored('desktop-sound')!=='false',notification:getStored('desktop-alerts')!=='false'}).catch(console.error);}
export function setupDesktop(){if(desktop)void listen('desktop-quit',()=>{void quitDesktop().catch(e=>window.alert(String(e)));}).catch(console.error);}
