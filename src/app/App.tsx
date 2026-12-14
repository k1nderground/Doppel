import {useCallback,useEffect,useRef,useState} from 'react';
import type {PointerEvent as ReactPointerEvent} from 'react';
import {invoke} from '@tauri-apps/api/core';
import {listen} from '@tauri-apps/api/event';
import {t} from '../locales';
import type {Key} from '../locales';
import {engineStatus} from '../shared/native';
import {effectiveTheme,parsePreferences} from '../shared/preferences';
import type {EngineStatus,Language,Theme} from '../shared/contracts';
import {ModelPanel} from '../features/models/ModelPanel';
import {ExplorerPanel} from '../features/explorer/ExplorerPanel';
import {CameraDialog} from '../features/camera/CameraDialog';
import {ImagePane,ImageViewport} from '../features/workspace/ImagePane';
import {clamp} from '../features/workspace/geometry';
import type {ImageInfo,Slot} from '../features/workspace/types';

const failedStatus=(error:string):EngineStatus=>({ready:false,python:'',providers:[],protocol:1,error});
function storedNumber(key:string,value:number,min:number,max:number){const raw=localStorage.getItem(key);const n=raw===null?value:Number(raw);return Number.isFinite(n)?clamp(n,min,max):value;}
export function App(){
 const [prefs,setPrefs]=useState(()=>parsePreferences(localStorage.getItem('doppel.preferences'),navigator.language));
 const [systemDark,setSystemDark]=useState(()=>matchMedia('(prefers-color-scheme: dark)').matches);
 const [bundle,setBundle]=useState<string|null>(null);const selected=useCallback((id:string|null)=>setBundle(id),[]);
 const [status,setStatus]=useState<EngineStatus|null>(null);
 const [tab,setTab]=useState<'explorer'|'models'>('explorer');const [settings,setSettings]=useState(false),[camera,setCamera]=useState(false);
 const [images,setImages]=useState<Record<Slot,ImageInfo|null>>({original:null,stock:null});
 const [loading,setLoading]=useState<Slot|null>(null),[imageError,setImageError]=useState(false);const revisions=useRef({original:0,stock:0});
 const [inspectorWidth,setInspectorWidth]=useState(()=>storedNumber('doppel.inspectorWidth',310,220,500));const [inputHeight,setInputHeight]=useState(()=>storedNumber('doppel.inputHeight',43,25,70));const [inputWidth,setInputWidth]=useState(()=>storedNumber('doppel.inputWidth',50,25,75));
 const workspace=useRef<HTMLElement>(null),imagesArea=useRef<HTMLDivElement>(null),inputRow=useRef<HTMLDivElement>(null);
 const label=(key:Key)=>t(prefs.language,key);
 useEffect(()=>{const q=matchMedia('(prefers-color-scheme: dark)');const listener=()=>setSystemDark(q.matches);q.addEventListener('change',listener);return()=>q.removeEventListener('change',listener);},[]);
 useEffect(()=>{document.documentElement.dataset.theme=effectiveTheme(prefs.theme,systemDark);document.documentElement.lang=prefs.language;localStorage.setItem('doppel.preferences',JSON.stringify(prefs));},[prefs,systemDark]);
 useEffect(()=>{localStorage.setItem('doppel.inspectorWidth',String(inspectorWidth));localStorage.setItem('doppel.inputHeight',String(inputHeight));localStorage.setItem('doppel.inputWidth',String(inputWidth));},[inspectorWidth,inputHeight,inputWidth]);
 const check=()=>{setStatus(null);void engineStatus().then(setStatus,()=>setStatus(failedStatus('ENGINE_UNAVAILABLE')));};
 useEffect(check,[]);
 const load=useCallback(async(slot:Slot,path?:string)=>{const seq=++revisions.current[slot];setLoading(slot);setImageError(false);try{const info=path?await invoke<ImageInfo>('open_granted_image',{path}):await invoke<ImageInfo|null>('pick_image');if(info&&revisions.current[slot]===seq)setImages(previous=>({...previous,[slot]:info}));}catch{if(revisions.current[slot]===seq)setImageError(true);}finally{if(revisions.current[slot]===seq)setLoading(prev=>prev===slot?null:prev);}},[]);
 useEffect(()=>{let active=true;const stop=listen<{paths:string[];x:number;y:number}>('doppel-drop',event=>{if(!active)return;const {paths,x,y}=event.payload;const target=document.elementFromPoint(x/devicePixelRatio,y/devicePixelRatio)?.closest<HTMLElement>('[data-slot]');const slot=target?.dataset.slot==='stock'?'stock':'original';if(paths[0])void load(slot,paths[0]);});return()=>{active=false;void stop.then(fn=>fn());};},[load]);
 useEffect(()=>{function key(e:KeyboardEvent){if(e.metaKey&&e.key.toLowerCase()==='o'&&!(e.target instanceof HTMLInputElement||e.target instanceof HTMLTextAreaElement)){e.preventDefault();void load('original');}}window.addEventListener('keydown',key);return()=>window.removeEventListener('keydown',key);},[load]);
 const clear=(slot:Slot)=>{revisions.current[slot]++;setImages(prev=>({...prev,[slot]:null}));setLoading(prev=>prev===slot?null:prev);};
 const cameraUse=(image:ImageInfo)=>{revisions.current.stock++;setImages(prev=>({...prev,stock:image}));setCamera(false);};
 function resize(e:ReactPointerEvent<HTMLDivElement>,axis:'inspector'|'height'|'input') {if(e.buttons!==1)return;const bounds=(axis==='inspector'?workspace.current:axis==='height'?imagesArea.current:inputRow.current)?.getBoundingClientRect();if(!bounds)return;e.preventDefault();if(!e.currentTarget.hasPointerCapture(e.pointerId))e.currentTarget.setPointerCapture(e.pointerId);if(axis==='inspector')setInspectorWidth(clamp(bounds.right-e.clientX,220,Math.min(500,bounds.width*.45)));else if(axis==='height')setInputHeight(clamp((e.clientY-bounds.top)/bounds.height*100,25,70));else setInputWidth(clamp((e.clientX-bounds.left)/bounds.width*100,25,75));}
 function splitter(axis:'inspector'|'height'|'input',orientation:'vertical'|'horizontal'){return <div className={`splitter ${orientation}`} role="separator" aria-label={axis==='inspector'?'Inspector width':axis==='height'?'Input height':'Input width'} aria-orientation={orientation} tabIndex={0} onPointerDown={e=>resize(e,axis)} onPointerMove={e=>resize(e,axis)} onKeyDown={e=>{if(!['ArrowLeft','ArrowRight','ArrowUp','ArrowDown'].includes(e.key))return;e.preventDefault();const delta=['ArrowLeft','ArrowUp'].includes(e.key)?-3:3;if(axis==='inspector')setInspectorWidth(w=>clamp(w-delta*8,220,500));else if(axis==='height')setInputHeight(h=>clamp(h+delta,25,70));else setInputWidth(w=>clamp(w+delta,25,75));}}/>;}
 return <main className="app-shell">
  <header className="toolbar"><div className="branding"><span className="mark" aria-hidden="true">◐</span><strong>Doppel</strong><small>0.1</small></div><div className="toolbar-actions">{(['preview','process','save','history'] as const).map(key=><button key={key} disabled>{label(key)}</button>)}<button onClick={()=>setSettings(v=>!v)}>{label('settings')}</button></div></header>
  <section ref={workspace} className="workspace" style={{gridTemplateColumns:`minmax(0,1fr) 6px minmax(220px,min(${inspectorWidth}px,45%))`}}>
   <div ref={imagesArea} className="image-workspace" style={{gridTemplateRows:`${inputHeight}% 6px minmax(0,1fr)`}}>
    <div ref={inputRow} className="input-row" style={{gridTemplateColumns:`minmax(0,${inputWidth}fr) 6px minmax(0,${100-inputWidth}fr)`}}>
      <ImagePane title={label('original')} slot="original" image={images.original} empty={label('selectOriginal')} openLabel={label('openImage')} cameraLabel={label('camera')} clearLabel={label('clear')} onOpen={()=>void load('original')} onClear={()=>clear('original')} onDrop={path=>void load('original',path)}/>
      {splitter('input','vertical')}
      <ImagePane title={label('stock')} slot="stock" image={images.stock} empty={label('selectStock')} openLabel={label('openImage')} cameraLabel={label('camera')} clearLabel={label('clear')} onOpen={()=>void load('stock')} onCamera={()=>setCamera(true)} onClear={()=>clear('stock')} onDrop={path=>void load('stock',path)}/>
    </div>
    {splitter('height','horizontal')}
    <section className="panel result"><h2>{label('result')}</h2><ImageViewport image={null} empty={label('awaitingResult')}/></section>
   </div>
   {splitter('inspector','vertical')}
   <aside className="panel inspector"><div role="tablist" className="tabs">{(['explorer','models'] as const).map(key=><button key={key} role="tab" aria-selected={tab===key} onClick={()=>setTab(key)}>{label(key)}</button>)}</div><div className="model-container" hidden={tab!=='explorer'}><ExplorerPanel language={prefs.language} onStock={path=>void load('stock',path)}/></div><div className="model-container" hidden={tab!=='models'}><ModelPanel language={prefs.language} ready={status?.ready===true} onSelected={selected}/></div></aside>
  </section>
  <footer className="status"><span className={`indicator ${status?.ready?'ready':''}`}/><span>{label(status===null?'initializing':status.ready?'ready':'unavailable')}</span>{status?.ready&&<span className="muted">Python {status.python} · {status.providers.includes('CoreMLExecutionProvider')?'CoreML / CPU':'CPU'}</span>}{status&&!status.ready&&<button onClick={check}>{label('retry')}</button>}{bundle&&<span className="muted">{bundle==='ghost'?'GHOST 1':'SimSwap 256'}</span>}{loading&&<span>{label('working')}</span>}{imageError&&<span role="alert" className="status-error">{label('imageError')}</span>}<span className="offline">{label('offline')}</span></footer>
  {settings&&<div className="dialog-backdrop"><section role="dialog" aria-modal="true" aria-label={label('settings')} className="settings"><h2>{label('settings')}</h2><label>{label('language')}<select value={prefs.language} onChange={e=>setPrefs(p=>({...p,language:e.target.value as Language}))}><option value="en">English</option><option value="ru">Русский</option></select></label><label>{label('theme')}<select value={prefs.theme} onChange={e=>setPrefs(p=>({...p,theme:e.target.value as Theme}))}>{(['system','light','dark'] as const).map(value=><option key={value} value={value}>{label(value)}</option>)}</select></label><button disabled={status===null} onClick={()=>{setStatus(null);void invoke<EngineStatus>('repair_runtime').then(setStatus,()=>setStatus(failedStatus('RUNTIME_INSTALL_FAILED')));}}>{label('repair')}</button><button onClick={()=>setSettings(false)}>{label('close')}</button></section></div>}
  {camera&&<CameraDialog language={prefs.language} onClose={()=>setCamera(false)} onUse={cameraUse}/>}
 </main>;
}
