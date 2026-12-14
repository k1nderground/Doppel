import {useCallback,useEffect,useRef,useState} from 'react';
import {invoke} from '@tauri-apps/api/core';
import {listen} from '@tauri-apps/api/event';
export type UpdateInfo={status:'current'|'available'|'unavailable'|'installed'|'rolledBack';version:string|null;notes:string|null;backupAvailable:boolean};
export type UpdateProgress={bytes:number;total:number|null};
export type UpdateState={enabled:boolean;info:UpdateInfo|null;busy:boolean;progress:UpdateProgress|null;error:string|null};
export function useUpdates(){const [enabled,setEnabled]=useState(()=>localStorage.getItem('doppel.autoUpdates')!=='false');const [info,setInfo]=useState<UpdateInfo|null>(null),[busy,setBusy]=useState(false),[progress,setProgress]=useState<UpdateProgress|null>(null),[error,setError]=useState<string|null>(null);const busyRef=useRef(false);
 useEffect(()=>{localStorage.setItem('doppel.autoUpdates',String(enabled));},[enabled]);
 useEffect(()=>{let mounted=true;const stop=listen<UpdateProgress>('update-progress',event=>{if(mounted)setProgress(event.payload)});return()=>{mounted=false;void stop.then(fn=>fn());};},[]);
 const check=useCallback(async()=>{if(busyRef.current)return;busyRef.current=true;setBusy(true);setError(null);try{setInfo(await invoke<UpdateInfo>('check_update'));}catch{setInfo({status:'unavailable',version:null,notes:null,backupAvailable:false});}finally{busyRef.current=false;setBusy(false);}},[]);
 useEffect(()=>{if(!enabled)return;void check();const timer=setInterval(()=>void check(),24*60*60*1000);return()=>clearInterval(timer);},[enabled,check]);
 async function install(confirmed:boolean){if(!confirmed||busyRef.current||info?.status!=='available'||!info.version)return;busyRef.current=true;setBusy(true);setError(null);setProgress({bytes:0,total:null});try{setInfo(await invoke<UpdateInfo>('install_update',{version:info.version,confirmed:true}));}catch(e){setError(typeof e==='string'?e:'UPDATE_INSTALL_FAILED');}finally{busyRef.current=false;setBusy(false);setProgress(null);}}
 async function rollback(confirmed:boolean){if(!confirmed||busyRef.current||!info?.backupAvailable)return;busyRef.current=true;setBusy(true);setError(null);try{setInfo(await invoke<UpdateInfo>('rollback_update',{confirmed:true}));}catch(e){setError(typeof e==='string'?e:'ROLLBACK_FAILED');}finally{busyRef.current=false;setBusy(false);}}
 const cancel=()=>{setError('UPDATE_CANCEL_PENDING');void invoke('cancel_update').catch(()=>{});};const restart=(confirmed:boolean)=>{if(confirmed)void invoke('restart_app',{confirmed:true}).catch(()=>setError('UPDATE_RESTART_FAILED'));};
 const state:UpdateState={enabled,info,busy,progress,error};return {state,setEnabled,check,install,rollback,cancel,restart};
}
