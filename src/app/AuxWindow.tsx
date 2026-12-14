import {useEffect,useState} from 'react';
import {invoke} from '@tauri-apps/api/core';
import {listen} from '@tauri-apps/api/event';
import {SettingsPanel} from '../features/settings/SettingsPanel';
import type {SettingsData,SettingsAction} from '../features/settings/SettingsPanel';
import {HistoryPanel} from '../features/history/HistoryPanel';
import type {HistoryData} from '../features/history/HistoryPanel';
import {effectiveTheme} from '../shared/preferences';
export function AuxWindow({kind}:{kind:'settings'|'history'}){const [data,setData]=useState<SettingsData|HistoryData|null>(null);useEffect(()=>{let mounted=true;const stop=listen<SettingsData|HistoryData>('aux-state',event=>{if(mounted)setData(event.payload)});void invoke<SettingsData|HistoryData|null>('get_aux',{kind}).then(value=>{if(mounted&&value)setData(value);});return()=>{mounted=false;void stop.then(fn=>fn());};},[kind]);useEffect(()=>{if(!data)return;const prefs='prefs' in data?data.prefs:data;document.documentElement.lang=prefs.language;document.documentElement.dataset.theme=effectiveTheme(prefs.theme,matchMedia('(prefers-color-scheme: dark)').matches);},[data]);const close=()=>void invoke('close_aux',{kind});const action=(action:SettingsAction|{type:'go';index:number})=>void invoke('aux_action',{kind,action});if(!data)return <div className="canvas-empty">Doppel…</div>;return <div className="aux-window">{'prefs' in data?<SettingsPanel data={data} onAction={action} onClose={close}/>:<HistoryPanel data={data} onGo={index=>action({type:'go',index})} onClose={close}/>}</div>;}
