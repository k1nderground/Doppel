import {useEffect,useState} from 'react';
import {invoke} from '@tauri-apps/api/core';
import {ImageViewport,defaultView} from '../workspace/ImagePane';
import type {ImageInfo} from '../workspace/types';
import type {Language} from '../../shared/contracts';
import type {ProcessedResult} from '../processing/useProcessing';
import {t} from '../../locales';
type CompareMode='original'|'result'|'sideBySide'|'split';
export function CompareViewport({original,result,language,onLoaded}:{original:ImageInfo|null;result:ProcessedResult|null;language:Language;onLoaded:(id:string)=>void}){
 const [mode,setMode]=useState<CompareMode>('result'),[view,setView]=useState(defaultView),[split,setSplit]=useState(50),[fullscreen,setFullscreen]=useState(false);const l=(key:Parameters<typeof t>[1])=>t(language,key);
 useEffect(()=>{setView(defaultView());},[original?.id]);useEffect(()=>{if(result)setMode(previous=>previous==='original'?'result':previous);},[result?.jobId]);
 function toggle(value:boolean){setFullscreen(value);void invoke('toggle_fullscreen',{enabled:value}).catch(()=>{});}
 useEffect(()=>{function key(e:KeyboardEvent){if(e.key==='Escape'&&fullscreen){setFullscreen(false);void invoke('toggle_fullscreen',{enabled:false}).catch(()=>{});}}window.addEventListener('keydown',key);return()=>window.removeEventListener('keydown',key);},[fullscreen]);
 const full=result?.mode==='full';const output=result?.image??null;const image=mode==='original'?original:output;
 return <div className={`compare-workspace ${fullscreen?'comparison-fullscreen':''}`}><div className="compare-toolbar"><div className="compare-modes" role="group" aria-label={l('comparison')}>
 {(['original','result','sideBySide','split'] as const).map(item=><button key={item} aria-pressed={mode===item} disabled={item==='original'?!original:item==='result'?!output:!original||!output} onClick={()=>setMode(item)}>{l(item)}</button>)}</div><button disabled={!original&&!output} onClick={()=>toggle(!fullscreen)} title={l(fullscreen?'exitFullscreen':'fullscreen')}>{l(fullscreen?'exitFullscreen':'fullscreen')}</button></div>
 <div className={`compare-area ${mode==='sideBySide'?'side-by-side':''}`} data-compare-mode={mode}>{mode==='sideBySide'?<><div className="compare-half"><span>{l('original')}</span><ImageViewport language={language} image={original} empty={l('selectOriginal')} sharedView={view} onViewChange={setView} fullQuality={full}/></div><div className="compare-half"><span>{l('result')}</span><ImageViewport language={language} image={output} empty={l('awaitingResult')} sharedView={view} onViewChange={setView} fullQuality={full} onLoaded={onLoaded}/></div></>:<ImageViewport language={language} image={image} empty={l('awaitingResult')} sharedView={view} onViewChange={setView} fullQuality={full} onLoaded={onLoaded} overlay={mode==='split'?original:null} split={split}/>}</div>
 {mode==='split'&&<label className="split-range">{l('original')}<input type="range" min="0" max="100" value={split} aria-label={l('splitPosition')} onChange={e=>setSplit(Number(e.target.value))}/>{l('result')}</label>}</div>;
}
