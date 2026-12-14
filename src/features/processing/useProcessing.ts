import {useEffect,useRef,useState} from 'react';
import {invoke} from '@tauri-apps/api/core';
import {listen} from '@tauri-apps/api/event';
import type {Assignments} from '../faces/groups';
import type {ImageInfo} from '../workspace/types';
export type Settings={feather:number;blend:number;restoration:number;colorCorrection:boolean};
export const defaultSettings:Settings={feather:.12,blend:1,restoration:0,colorCorrection:false};
export type Mode='preview'|'full';
export type ProcessedResult={jobId:string;revision:number;image:ImageInfo;mode:Mode;width:number;height:number;timings:Record<string,number>;restorationUsed:boolean};
export type ResultSnapshot={data:ProcessedResult;original:ImageInfo;key:string;started:number;shownMs:number|null};
type Progress={stage:'preparing'|'embedding'|'swapping'|'encoding';done:number;total:number;elapsedMs:number};
type Active={id:string;mode:Mode;started:number;progress:Progress|null;cancelled:boolean};
function newJobId(){if(typeof crypto.randomUUID==='function')return crypto.randomUUID();const bytes=crypto.getRandomValues(new Uint8Array(16));bytes[6]=(bytes[6]!&15)|64;bytes[8]=(bytes[8]!&63)|128;const h=Array.from(bytes,b=>b.toString(16).padStart(2,'0')).join('');return `${h.slice(0,8)}-${h.slice(8,12)}-${h.slice(12,16)}-${h.slice(16,20)}-${h.slice(20)}`;}
export function processKey(original:ImageInfo|null,stock:ImageInfo|null,assignments:Assignments,bundle:string|null,settings:Settings){return JSON.stringify([original?.id,stock?.id,assignments.groups.map(g=>[g.sourceFaceId,g.targetFaceIds]),bundle,settings]);}
export function useProcessing(original:ImageInfo|null,stock:ImageInfo|null,assignments:Assignments,bundle:string|null,settings:Settings){
 const key=processKey(original,stock,assignments,bundle,settings);const currentKey=useRef(key);currentKey.current=key;
 const [result,setResult]=useState<ResultSnapshot|null>(null);
 const [active,setActive]=useState<Active|null>(null),[elapsed,setElapsed]=useState(0),[error,setError]=useState<string|null>(null);
 const activeRef=useRef<Active|null>(null);
 const ready=!!original&&!!stock&&!!bundle&&assignments.groups.some(g=>g.targetFaceIds.length>0);
 useEffect(()=>{let mounted=true;const stop=listen<{jobId:string;progress:Progress}>('job-progress',event=>{const a=activeRef.current;if(mounted&&a?.id===event.payload.jobId){const next={...a,progress:event.payload.progress};activeRef.current=next;setActive(next);}});return()=>{mounted=false;void stop.then(fn=>fn());};},[]);
 useEffect(()=>{if(!active)return;const tick=()=>setElapsed(performance.now()-active.started);tick();const timer=setInterval(tick,100);return()=>clearInterval(timer);},[active?.id,active?.started]);
 async function start(mode:Mode){if(!ready||!original||!stock||!bundle||activeRef.current)return;const id=newJobId(),started=performance.now(),snapshot=key;const a:Active={id,mode,started,progress:null,cancelled:false};activeRef.current=a;setActive(a);setError(null);setElapsed(0);try{const data=await invoke<ProcessedResult>('start_job',{job:{jobId:id,revision:assignments.revision,originalId:original.id,stockId:stock.id,bundle,groups:assignments.groups.filter(g=>g.targetFaceIds.length).map(g=>({sourceFaceId:g.sourceFaceId,targetFaceIds:g.targetFaceIds})),mode,settings}});if(activeRef.current?.id===id&&!activeRef.current.cancelled&&currentKey.current===snapshot&&data.jobId===id)setResult({data,original,key:snapshot,started,shownMs:null});}catch(err){if(!activeRef.current?.cancelled)setError(typeof err==='string'?err:'JOB_FAILED');}finally{if(activeRef.current?.id===id){activeRef.current=null;setActive(null);}}}
 async function cancel(){const a=activeRef.current;if(!a||a.cancelled)return;const next={...a,cancelled:true};activeRef.current=next;setActive(next);try{await invoke('cancel_job',{jobId:a.id});}catch{setError('JOB_CANCEL_FAILED');}}
 function imageLoaded(id:string){setResult(prev=>prev?.data.image.id===id&&prev.shownMs===null?{...prev,shownMs:performance.now()-prev.started}:prev);}
 return {ready,active,elapsed,error,result,stale:!!result&&result.key!==key,start,cancel,imageLoaded,key,setResult};
}
