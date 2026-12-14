import {useCallback,useEffect,useRef,useState} from 'react';
import type {PointerEvent as ReactPointerEvent} from 'react';
import {invoke} from '@tauri-apps/api/core';
import {listen} from '@tauri-apps/api/event';
import {t} from '../locales';
import type {Key} from '../locales';
import {engineStatus} from '../shared/native';
import {effectiveTheme,parsePreferences} from '../shared/preferences';
import type {EngineStatus,Language,Theme,Face,Box} from '../shared/contracts';
import {ModelPanel} from '../features/models/ModelPanel';
import {ExplorerPanel} from '../features/explorer/ExplorerPanel';
import {CameraDialog} from '../features/camera/CameraDialog';
import {ImagePane,ImageViewport} from '../features/workspace/ImagePane';
import {clamp} from '../features/workspace/geometry';
import type {ImageInfo,Slot} from '../features/workspace/types';
import {FaceLayer} from '../features/faces/FaceLayer';
import {assignTarget,emptyAssignments,invalidate,removeSource,removeTarget,selectSource,setMultiple} from '../features/faces/groups';

const failedStatus=(error:string):EngineStatus=>({ready:false,python:'',providers:[],protocol:1,error});
function storedNumber(key:string,value:number,min:number,max:number){const raw=localStorage.getItem(key);const n=raw===null?value:Number(raw);return Number.isFinite(n)?clamp(n,min,max):value;}
export function App(){
 const [prefs,setPrefs]=useState(()=>parsePreferences(localStorage.getItem('doppel.preferences'),navigator.language));
 const [systemDark,setSystemDark]=useState(()=>matchMedia('(prefers-color-scheme: dark)').matches);
 const [bundle,setBundle]=useState<string|null>(null);const selected=useCallback((id:string|null)=>setBundle(id),[]);
 const [assignments,setAssignments]=useState(emptyAssignments);const [faces,setFaces]=useState<Record<Slot,Face[]>>({original:[],stock:[]});const [faceState,setFaceState]=useState<Record<Slot,'idle'|'detecting'|'done'|'error'>>({original:'idle',stock:'idle'});const [roiSlot,setRoiSlot]=useState<Slot|null>(null);const detectionSeq=useRef({original:0,stock:0});const [notice,setNotice]=useState<Key|null>(null);const [conflict,setConflict]=useState<{type:'target';id:string}|{type:'multiple'}|null>(null);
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
 const load=useCallback(async(slot:Slot,path?:string)=>{const seq=++revisions.current[slot];setLoading(slot);setImageError(false);try{const info=path?await invoke<ImageInfo>('open_granted_image',{path}):await invoke<ImageInfo|null>('pick_image');if(info&&revisions.current[slot]===seq){detectionSeq.current[slot]++;setFaces(prev=>({...prev,[slot]:[]}));setAssignments(prev=>invalidate(prev,slot));setImages(previous=>({...previous,[slot]:info}));}}catch{if(revisions.current[slot]===seq)setImageError(true);}finally{if(revisions.current[slot]===seq)setLoading(prev=>prev===slot?null:prev);}},[]);
 useEffect(()=>{let active=true;const stop=listen<{paths:string[];x:number;y:number}>('doppel-drop',event=>{if(!active)return;const {paths,x,y}=event.payload;const target=document.elementFromPoint(x/devicePixelRatio,y/devicePixelRatio)?.closest<HTMLElement>('[data-slot]');const slot=target?.dataset.slot==='stock'?'stock':'original';if(paths[0])void load(slot,paths[0]);});return()=>{active=false;void stop.then(fn=>fn());};},[load]);
 useEffect(()=>{function key(e:KeyboardEvent){if(e.metaKey&&e.key.toLowerCase()==='o'&&!(e.target instanceof HTMLInputElement||e.target instanceof HTMLTextAreaElement)){e.preventDefault();void load('original');}}window.addEventListener('keydown',key);return()=>window.removeEventListener('keydown',key);},[load]);
 const clear=(slot:Slot)=>{revisions.current[slot]++;detectionSeq.current[slot]++;setFaces(prev=>({...prev,[slot]:[]}));setAssignments(prev=>invalidate(prev,slot));setImages(prev=>({...prev,[slot]:null}));setLoading(prev=>prev===slot?null:prev);};
 const cameraUse=(image:ImageInfo)=>{revisions.current.stock++;detectionSeq.current.stock++;setFaces(prev=>({...prev,stock:[]}));setAssignments(prev=>invalidate(prev,'stock'));setImages(prev=>({...prev,stock:image}));setCamera(false);};
 const detect=useCallback(async(slot:Slot,image:ImageInfo,roi?:Box)=>{const seq=++detectionSeq.current[slot];setFaceState(prev=>({...prev,[slot]:'detecting'}));try{const result=await invoke<{faces:Face[];imageId:string;revision:number}>('detect_faces',{imageId:image.id,revision:seq,roi:roi??null});if(seq===detectionSeq.current[slot]&&result.imageId===image.id){setFaces(prev=>({...prev,[slot]:result.faces}));setFaceState(prev=>({...prev,[slot]:'done'}));}}catch{if(seq===detectionSeq.current[slot])setFaceState(prev=>({...prev,[slot]:'error'}));}},[]);
 useEffect(()=>{setAssignments(prev=>invalidate(prev,'model'));setFaces({original:[],stock:[]});detectionSeq.current.original++;detectionSeq.current.stock++;},[bundle]);
 useEffect(()=>{if(status?.ready&&bundle&&images.original)void detect('original',images.original);},[status?.ready,bundle,images.original,detect]);
 useEffect(()=>{if(status?.ready&&bundle&&images.stock)void detect('stock',images.stock);},[status?.ready,bundle,images.stock,detect]);
 function clickFace(slot:Slot,id:string){setNotice(null);if(slot==='stock'){setAssignments(prev=>selectSource(prev,id));return;}const decision=assignTarget(assignments,id);if(decision.type==='applied')setAssignments(decision.state);else if(decision.type==='conflict')setConflict({type:'target',id});else setNotice('selectSource');}
 function removeFace(slot:Slot,id:string){setAssignments(prev=>slot==='stock'?removeSource(prev,id):removeTarget(prev,id));}
 function toggleMultiple(){const next=setMultiple(assignments,!assignments.multiple);if(next)setAssignments(next);else setConflict({type:'multiple'});}
 function confirmConflict(){if(!conflict)return;if(conflict.type==='target'){const result=assignTarget(assignments,conflict.id,true);if(result.type==='applied')setAssignments(result.state);}else{const next=setMultiple(assignments,false,true);if(next)setAssignments(next);}setConflict(null);}
 function faceHint(slot:Slot){if(!images[slot])return undefined;if(!bundle)return label('noModel');if(faceState[slot]==='detecting')return label('detecting');if(faceState[slot]==='error')return label('detectionError');if(faceState[slot]==='done'&&!faces[slot].length)return label('noFaces');return undefined;}
 function faceLayer(slot:Slot){const image=images[slot];return image&&<FaceLayer slot={slot} image={image} faces={faces[slot]} groups={assignments.groups} activeId={assignments.activeId} roiMode={roiSlot===slot} faceLabel={label('face')} onSelect={id=>clickFace(slot,id)} onRemove={id=>removeFace(slot,id)} onRoi={roi=>{setRoiSlot(null);void detect(slot,image,roi);}}/>;}
 function roiButton(slot:Slot){return images[slot]&&<button disabled={!bundle||faceState[slot]==='detecting'} title={label('manualRegion')} aria-label={label('manualRegion')} aria-pressed={roiSlot===slot} className={roiSlot===slot?'roi-active':''} onClick={()=>setRoiSlot(prev=>prev===slot?null:slot)}>▧</button>;}
 function resize(e:ReactPointerEvent<HTMLDivElement>,axis:'inspector'|'height'|'input') {if(e.buttons!==1)return;const bounds=(axis==='inspector'?workspace.current:axis==='height'?imagesArea.current:inputRow.current)?.getBoundingClientRect();if(!bounds)return;e.preventDefault();if(!e.currentTarget.hasPointerCapture(e.pointerId))e.currentTarget.setPointerCapture(e.pointerId);if(axis==='inspector')setInspectorWidth(clamp(bounds.right-e.clientX,220,Math.min(500,bounds.width*.45)));else if(axis==='height')setInputHeight(clamp((e.clientY-bounds.top)/bounds.height*100,25,70));else setInputWidth(clamp((e.clientX-bounds.left)/bounds.width*100,25,75));}
 function splitter(axis:'inspector'|'height'|'input',orientation:'vertical'|'horizontal'){return <div className={`splitter ${orientation}`} role="separator" aria-label={axis==='inspector'?'Inspector width':axis==='height'?'Input height':'Input width'} aria-orientation={orientation} tabIndex={0} onPointerDown={e=>resize(e,axis)} onPointerMove={e=>resize(e,axis)} onKeyDown={e=>{if(!['ArrowLeft','ArrowRight','ArrowUp','ArrowDown'].includes(e.key))return;e.preventDefault();const delta=['ArrowLeft','ArrowUp'].includes(e.key)?-3:3;if(axis==='inspector')setInspectorWidth(w=>clamp(w-delta*8,220,500));else if(axis==='height')setInputHeight(h=>clamp(h+delta,25,70));else setInputWidth(w=>clamp(w+delta,25,75));}}/>;}
 return <main className="app-shell">
  <header className="toolbar"><div className="branding"><span className="mark" aria-hidden="true">◐</span><strong>Doppel</strong><small>0.1</small></div><div className="toolbar-actions">{(['preview','process','save','history'] as const).map(key=><button key={key} disabled>{label(key)}</button>)}<button onClick={()=>setSettings(v=>!v)}>{label('settings')}</button></div></header>
  <div className="group-bar"><label><input type="checkbox" checked={assignments.multiple} onChange={toggleMultiple}/>{label('multiple')}</label><div className="group-chips">{assignments.groups.map(g=><button key={g.id} style={{borderColor:g.color}} aria-pressed={g.id===assignments.activeId} title={`${label('activeGroup')} ${g.number}`} onClick={()=>setAssignments(prev=>({...prev,activeId:g.id}))}><i style={{background:g.color}}/>{g.number} · {g.targetFaceIds.length}</button>)}</div><span className="group-hint">{label(notice??'assignHint')}</span></div>
  <section ref={workspace} className="workspace" style={{gridTemplateColumns:`minmax(0,1fr) 6px minmax(220px,min(${inspectorWidth}px,45%))`}}>
   <div ref={imagesArea} className="image-workspace" style={{gridTemplateRows:`${inputHeight}% 6px minmax(0,1fr)`}}>
    <div ref={inputRow} className="input-row" style={{gridTemplateColumns:`minmax(0,${inputWidth}fr) 6px minmax(0,${100-inputWidth}fr)`}}>
      <ImagePane title={label('original')} slot="original" image={images.original} empty={label('selectOriginal')} openLabel={label('openImage')} cameraLabel={label('camera')} clearLabel={label('clear')} onOpen={()=>void load('original')} onClear={()=>clear('original')} onDrop={path=>void load('original',path)} actions={roiButton('original')} hint={faceHint('original')}>{faceLayer('original')}</ImagePane>
      {splitter('input','vertical')}
      <ImagePane title={label('stock')} slot="stock" image={images.stock} empty={label('selectStock')} openLabel={label('openImage')} cameraLabel={label('camera')} clearLabel={label('clear')} onOpen={()=>void load('stock')} onCamera={()=>setCamera(true)} onClear={()=>clear('stock')} onDrop={path=>void load('stock',path)} actions={roiButton('stock')} hint={faceHint('stock')}>{faceLayer('stock')}</ImagePane>
    </div>
    {splitter('height','horizontal')}
    <section className="panel result"><h2>{label('result')}</h2><ImageViewport image={null} empty={label('awaitingResult')}/></section>
   </div>
   {splitter('inspector','vertical')}
   <aside className="panel inspector"><div role="tablist" className="tabs">{(['explorer','models'] as const).map(key=><button key={key} role="tab" aria-selected={tab===key} onClick={()=>setTab(key)}>{label(key)}</button>)}</div><div className="model-container" hidden={tab!=='explorer'}><ExplorerPanel language={prefs.language} onStock={path=>void load('stock',path)}/></div><div className="model-container" hidden={tab!=='models'}><ModelPanel language={prefs.language} ready={status?.ready===true} onSelected={selected}/></div></aside>
  </section>
  <footer className="status"><span className={`indicator ${status?.ready?'ready':''}`}/><span>{label(status===null?'initializing':status.ready?'ready':'unavailable')}</span>{status?.ready&&<span className="muted">Python {status.python} · {status.providers.includes('CoreMLExecutionProvider')?'CoreML / CPU':'CPU'}</span>}{status&&!status.ready&&<button onClick={check}>{label('retry')}</button>}{bundle&&<span className="muted">{bundle==='ghost'?'GHOST 1':'SimSwap 256'}</span>}{loading&&<span>{label('working')}</span>}{imageError&&<span role="alert" className="status-error">{label('imageError')}</span>}<span className="offline">{label('offline')}</span></footer>
  {settings&&<div className="dialog-backdrop"><section role="dialog" aria-modal="true" aria-label={label('settings')} className="settings"><h2>{label('settings')}</h2><label>{label('language')}<select value={prefs.language} onChange={e=>setPrefs(p=>({...p,language:e.target.value as Language}))}><option value="en">English</option><option value="ru">Русский</option></select></label><label>{label('theme')}<select value={prefs.theme} onChange={e=>setPrefs(p=>({...p,theme:e.target.value as Theme}))}>{(['system','light','dark'] as const).map(value=><option key={value} value={value}>{label(value)}</option>)}</select></label><button disabled={status===null} onClick={()=>{setStatus(null);void invoke<EngineStatus>('repair_runtime').then(setStatus,()=>setStatus(failedStatus('RUNTIME_INSTALL_FAILED')));}}>{label('repair')}</button><button onClick={()=>setSettings(false)}>{label('close')}</button></section></div>}
  {conflict&&<div className="dialog-backdrop"><section className="settings" role="alertdialog" aria-modal="true"><h2>{label(conflict.type==='target'?'replaceAssignment':'collapseGroups')}</h2>{conflict.type==='target'&&<p>{label('replaceDescription')}</p>}<div className="camera-actions"><button onClick={()=>setConflict(null)}>{label('cancel')}</button><button onClick={confirmConflict}>{label('replace')}</button></div></section></div>}
  {camera&&<CameraDialog language={prefs.language} onClose={()=>setCamera(false)} onUse={cameraUse}/>}
 </main>;
}
