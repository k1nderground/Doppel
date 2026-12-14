import {useEffect,useState} from 'react';
import {listen} from '@tauri-apps/api/event';
import {invoke} from '@tauri-apps/api/core';
import type {Language} from '../../shared/contracts';
import {t} from '../../locales';
export type ModelBundle={id:string;name:string;version:string;bytes:number;installedBytes:number;status:'ready'|'partial'|'missing';selected:boolean;provider:string|null;restoration:boolean;restorationBytes:number};
type Catalog={bundles:ModelBundle[];selected:string|null;default:string};
type Progress={asset:string;bytes:number;total:number};
function mb(bytes:number){return `${(bytes/1e6).toFixed(0)} MB`;}
export function ModelPanel({language,ready,onSelected,jobBusy=false}:{language:Language;ready:boolean;onSelected:(id:string|null,restoration:boolean)=>void;jobBusy?:boolean}){
 const [catalog,setCatalog]=useState<Catalog|null>(null),[busy,setBusy]=useState<string|null>(null),[progress,setProgress]=useState<Progress|null>(null),[error,setError]=useState(false),[optional,setOptional]=useState<Record<string,boolean>>({});
 const l=(key:Parameters<typeof t>[1])=>t(language,key);
 useEffect(()=>{let active=true;const stop=listen<Progress>('model-download',event=>{if(active)setProgress(event.payload)});return()=>{active=false;void stop.then(fn=>fn());};},[]);
 useEffect(()=>{if(!ready)return;let active=true;void invoke<Catalog>('model_action',{action:'list'}).then(data=>{if(active){setCatalog(data);onSelected(data.selected,data.bundles.find(b=>b.id===data.selected)?.restoration??false)}},()=>{if(active)setError(true)});return()=>{active=false};},[ready,onSelected]);
 async function act(action:'install'|'select'|'remove',bundle:ModelBundle){setError(false);setBusy(bundle.id);setProgress(null);try{const data=await invoke<Catalog>('model_action',{action,bundle:bundle.id,restoration:optional[bundle.id]??false});setCatalog(data);onSelected(data.selected,data.bundles.find(b=>b.id===data.selected)?.restoration??false);}catch{setError(true);}finally{setBusy(null);setProgress(null);}}
 if(!ready)return <div className="inspector-empty">{l('initializing')}</div>;
 return <div className="models-panel"><p className="model-notice">{l('licenseNotice')}</p>{error&&<div role="alert" className="model-error">{l('modelError')}</div>}{catalog?.bundles.map(bundle=><article className="model-card" key={bundle.id}><div className="model-title"><strong>{bundle.name}</strong>{bundle.id===catalog.default&&<span className="model-tag">{l('recommended')}</span>}</div><div className="model-meta">{mb(bundle.bytes)} · {l(bundle.status==='ready'?'installed':bundle.status==='partial'?'partial':'notInstalled')}</div><div className="model-meta">{bundle.selected?`${l('selected')} · ${bundle.provider??l('autoProvider')}`:l('autoProvider')}</div>{bundle.restoration?<span className="model-meta">GFPGAN · {l('installed')}</span>:<label className="model-option"><input type="checkbox" checked={optional[bundle.id]??false} onChange={e=>setOptional(old=>({...old,[bundle.id]:e.target.checked}))}/>GFPGAN (+{mb(bundle.restorationBytes)})</label>}
 {busy===bundle.id&&<div className="model-progress" role="status">{progress?<><div title={progress.asset}>{progress.asset}</div><progress value={progress.bytes} max={progress.total}/><small>{mb(progress.bytes)} / {mb(progress.total)}</small></>:l('working')}</div>}
 <div className="model-actions">{(bundle.status!=='ready'||(!bundle.restoration&&optional[bundle.id]))&&<button disabled={jobBusy||busy!==null} onClick={()=>void act('install',bundle)}>{l('download')}</button>}<button disabled={jobBusy||busy!==null||bundle.status!=='ready'||(bundle.selected&&bundle.provider!==null)} onClick={()=>void act('select',bundle)}>{l('selectModel')}</button><button disabled={jobBusy||busy!==null||bundle.status==='missing'} onClick={()=>void act('remove',bundle)}>{l('remove')}</button></div></article>)}{!catalog&&!error&&<p>{l('working')}</p>}</div>;
}
