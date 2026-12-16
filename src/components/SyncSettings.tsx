import React,{useEffect,useState} from 'react';
import {invoke} from '@tauri-apps/api/core';
import QRCode from 'qrcode';
import {applyPendingSync,getStored,setStored} from '../storage';
import {autoApplyStatus} from '../desktop';
type PairStatus={remaining:number;pending:string|null;approved:boolean;payload:string|null};
type Status={running:boolean;address:string|null};
type Device={id:string;name:string;created_at:number;revoked:boolean};
export function SyncSettings(){
 const [status,setStatus]=useState<Status|null>(null),[devices,setDevices]=useState<Device[]>([]),[pending,setPending]=useState(0),[live,setLive]=useState(false),[busy,setBusy]=useState(false),[error,setError]=useState(''),[confirm,setConfirm]=useState<Device|null>(null),[ip,setIp]=useState('');
 const [auto,setAuto]=useState(()=>getStored('sync-auto-apply')==='true');
 const [autoState,setAutoState]=useState(autoApplyStatus);
 useEffect(()=>{const t=window.setInterval(()=>setAutoState(autoApplyStatus()),1000);return()=>clearInterval(t);},[]);
 const [pair,setPair]=useState<PairStatus|null>(null),[qr,setQr]=useState<{payload:string;url:string}|null>(null);
 useEffect(()=>{let active=true;const poll=()=>void invoke<PairStatus>('sync_pair_status').then(p=>{if(active)setPair(p);}).catch(e=>{if(active)setError(String(e));});poll();const timer=window.setInterval(poll,1000);return()=>{active=false;clearInterval(timer);};},[]);
 useEffect(()=>{let active=true;const payload=pair?.payload;if(!payload){setQr(null);return;}void QRCode.toDataURL(payload,{width:280,margin:4,errorCorrectionLevel:'M'}).then(url=>{if(active)setQr({payload,url});}).catch(e=>{if(active)setError(String(e));});return()=>{active=false;};},[pair?.payload]);
 async function refresh(){const [s,d,p,l]=await Promise.all([invoke<Status>('sync_server_status'),invoke<Device[]>('sync_devices_list'),invoke<number>('sync_pending_count'),invoke<boolean>('sync_live_enabled')]);setStatus(s);setDevices(d);setPending(p);setLive(l);setPair(await invoke<PairStatus>('sync_pair_status'));}
 useEffect(()=>{let active=true;const poll=()=>{if(active)void refresh().catch(e=>{if(active)setError(String(e));});};poll();const timer=window.setInterval(poll,2000);return()=>{active=false;clearInterval(timer);};},[]);
 async function action(fn:()=>Promise<unknown>){setBusy(true);setError('');try{await fn();await refresh();}catch(e){setError(String(e));}finally{setBusy(false);}}
 return <div className="sync-settings"><div className="sync-main">
 <section className="a-card"><div className="heading"><h2>Local network server</h2><strong>{status===null?'Checking…':status.running?'Running':'Stopped'}</strong></div><p>Connect devices on your home network. No account or cloud service.</p>{status?.address&&<p className="sync-address">{status.address}</p>}
 {!status?.running&&<label>LAN IPv4 (optional)<input value={ip} onChange={e=>setIp(e.target.value)} placeholder="Auto-detect"/></label>}
 <button disabled={busy||status===null} onClick={()=>void action(()=>status?.running?invoke('sync_server_stop'):invoke('sync_server_start',{bindIp:ip.trim()||null}))}>{status?.running?'Stop server':'Start server'}</button><small>Server is off on app restart. Pair devices using the panel beside these settings.</small></section>
 <section className="a-card"><h2>Trusted devices</h2>{devices.length===0&&<p>No paired devices yet.</p>}{devices.map(d=><div className="sync-device" key={d.id}><div><strong>{d.name}</strong><small>{d.revoked?'Revoked':'Trusted'} · {new Date(d.created_at*1000).toLocaleDateString()}</small></div>{!d.revoked&&<button disabled={busy} onClick={()=>setConfirm(d)}>Revoke</button>}</div>)}{confirm&&<div className="sync-confirm" role="group" aria-label="Confirm revocation"><p>Revoke access for {confirm.name}? It must pair again to sync. Existing study data stays intact.</p><button disabled={busy} onClick={()=>{const id=confirm.id;setConfirm(null);void action(()=>invoke('sync_device_revoke',{id}));}}>Revoke access</button> <button onClick={()=>setConfirm(null)}>Cancel</button></div>}</section>
 <section className="a-card"><h2>Pending synchronization</h2><label><input type="checkbox" checked={auto} onChange={e=>{setAuto(e.target.checked);setStored('sync-auto-apply',JSON.stringify(e.target.checked));}}/> Automatically apply incoming changes</label><p>{auto?autoState:'Manual mode'}</p><small>Auto apply reloads the dashboard after 30 seconds without interaction, only with a reset timer. Unsaved drafts may be lost. Leave disabled while editing.</small><p>{pending} pending upload batch{pending===1?'':'es'}</p><button disabled={busy||!pending||!live} onClick={()=>void action(applyPendingSync)}>Apply pending sync (reload)</button><small>{live?'Finish and reset the timer before applying.':'Live upload test mode is disabled.'}</small></section>
 </div><section className="a-card sync-pair"><h2>Pair a device</h2><p>Scan the code using SICKTRACK on your other device. Keep the code private.</p>
 {!pair?.remaining?<button disabled={busy||!status?.running} onClick={()=>void action(()=>invoke('sync_pair_create'))}>Create pairing code</button>:<>
 <strong>Expires in {Math.floor(pair.remaining/60)}:{String(pair.remaining%60).padStart(2,'0')}</strong>
 {pair.pending?<div className="sync-confirm"><p>{pair.approved?'Approved — waiting for device to claim credentials':`Pairing request from ${pair.pending}`}</p>{!pair.approved&&<button disabled={busy} onClick={()=>void action(()=>invoke('sync_pair_approve'))}>Approve</button>} <button disabled={busy} onClick={()=>void action(()=>invoke('sync_pair_cancel'))}>{pair.approved?'Cancel':'Reject'}</button></div>:<>{qr&&qr.payload===pair.payload&&<img className="sync-qr" src={qr.url} alt="Private SICKTRACK pairing QR code"/>}<button disabled={busy} onClick={()=>void action(()=>invoke('sync_pair_cancel'))}>Cancel invitation</button></>}
 </>}
 <small>Android scanner is planned; use the local test client for now.</small></section>
 {error&&<section className="a-card" role="alert">{error} <button onClick={()=>setError('')}>Dismiss</button></section>}
 </div>;
}
