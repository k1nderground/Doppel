import {useCallback,useEffect,useState} from 'react';
import {t} from '../locales';
import type {Key} from '../locales';
import {engineStatus} from '../shared/native';
import {invoke} from '@tauri-apps/api/core';
import {ModelPanel} from '../features/models/ModelPanel';
import {effectiveTheme,parsePreferences} from '../shared/preferences';
import type {EngineStatus,Language,Theme} from '../shared/contracts';
export function App(){
 const [prefs,setPrefs]=useState(()=>parsePreferences(localStorage.getItem('doppel.preferences'),navigator.language));
 const [systemDark,setSystemDark]=useState(()=>matchMedia('(prefers-color-scheme: dark)').matches);
 const [bundle,setBundle]=useState<string|null>(null);const selected=useCallback((id:string|null)=>setBundle(id),[]);
 const [status,setStatus]=useState<EngineStatus|null>(null);const [tab,setTab]=useState<'explorer'|'models'>('explorer'); const [settings,setSettings]=useState(false);
 const label=(key:Key)=>t(prefs.language,key);
 useEffect(()=>{const q=matchMedia('(prefers-color-scheme: dark)');const listener=()=>setSystemDark(q.matches);q.addEventListener('change',listener);return()=>q.removeEventListener('change',listener);},[]);
 useEffect(()=>{document.documentElement.dataset.theme=effectiveTheme(prefs.theme,systemDark);document.documentElement.lang=prefs.language;localStorage.setItem('doppel.preferences',JSON.stringify(prefs));},[prefs,systemDark]);
 const check=()=>{setStatus(null);void engineStatus().then(setStatus,()=>setStatus({ready:false,python:'',providers:[],protocol:1,error:'ENGINE_UNAVAILABLE'}));};
 useEffect(check,[]);
 return <main className="app-shell"><header className="toolbar"><div className="branding"><span className="mark" aria-hidden="true">◐</span><strong>Doppel</strong><small>0.1</small></div><div className="toolbar-actions">{(['preview','process','save','history'] as const).map(key=><button key={key} disabled>{label(key)}</button>)}<button onClick={()=>setSettings(v=>!v)}>{label('settings')}</button></div></header>
 <section className="workspace"><div className="image-workspace"><div className="input-row"><section className="panel"><h2>{label('original')}</h2><div className="canvas-empty">{label('selectOriginal')}</div></section><section className="panel"><h2>{label('stock')}</h2><div className="canvas-empty">{label('selectStock')}</div></section></div><section className="panel result"><h2>{label('result')}</h2><div className="canvas-empty">{label('awaitingResult')}</div></section></div><aside className="panel inspector"><div role="tablist" className="tabs">{(['explorer','models'] as const).map(key=><button key={key} role="tab" aria-selected={tab===key} onClick={()=>setTab(key)}>{label(key)}</button>)}</div><div className="inspector-empty" hidden={tab!=='explorer'}>{label('preparing')}</div><div className="model-container" hidden={tab!=='models'}><ModelPanel language={prefs.language} ready={status?.ready===true} onSelected={selected}/></div></aside></section>
 <footer className="status"><span className={`indicator ${status?.ready?'ready':''}`}/><span>{label(status===null?'initializing':status.ready?'ready':'unavailable')}</span>{status?.ready&&<span className="muted">Python {status.python} · {status.providers.includes('CoreMLExecutionProvider')?'CoreML / CPU':'CPU'}</span>}{status&&!status.ready&&<button onClick={check}>{label('retry')}</button>}{bundle&&<span className="muted">{bundle==='ghost'?'GHOST 1':'SimSwap 256'}</span>}<span className="offline">{label('offline')}</span></footer>
 {settings&&<div className="dialog-backdrop"><section role="dialog" aria-modal="true" aria-label={label('settings')} className="settings"><h2>{label('settings')}</h2><label>{label('language')}<select value={prefs.language} onChange={e=>setPrefs(p=>({...p,language:e.target.value as Language}))}><option value="en">English</option><option value="ru">Русский</option></select></label><label>{label('theme')}<select value={prefs.theme} onChange={e=>setPrefs(p=>({...p,theme:e.target.value as Theme}))}>{(['system','light','dark'] as const).map(value=><option key={value} value={value}>{label(value)}</option>)}</select></label><button disabled={status===null} onClick={()=>{setStatus(null);void invoke<EngineStatus>('repair_runtime').then(setStatus,()=>setStatus({ready:false,python:'',providers:[],protocol:1,error:'RUNTIME_INSTALL_FAILED'}));}}>{label('repair')}</button><button onClick={()=>setSettings(false)}>{label('close')}</button></section></div>}</main>;
}
