import {useEffect,useRef,useState} from 'react';
import type {ReactNode,PointerEvent as ReactPointerEvent} from 'react';
import {convertFileSrc} from '@tauri-apps/api/core';
import type {Language} from '../../shared/contracts';
import {t} from '../../locales';
import {contain,clamp} from './geometry';
import type {ImageInfo,Slot} from './types';
export type ViewState={zoom:number;pan:{x:number;y:number}};
export const defaultView=():ViewState=>({zoom:1,pan:{x:0,y:0}});
export function ImageViewport({image,empty,children,onLoaded,sharedView,onViewChange,overlay,split=50,fullQuality=false,language='en'}:{image:ImageInfo|null;empty:string;children?:ReactNode;onLoaded?:(id:string)=>void;sharedView?:ViewState;onViewChange?:(view:ViewState)=>void;overlay?:ImageInfo|null;split?:number;fullQuality?:boolean;language?:Language}){
 const canvas=useRef<HTMLDivElement>(null);const [size,setSize]=useState({w:0,h:0});const [localView,setLocalView]=useState(defaultView);const view=sharedView??localView;const {zoom,pan}=view;
 const update=(next:ViewState)=>{if(onViewChange)onViewChange(next);else setLocalView(next)};
 const setZoom=(fn:(z:number)=>number)=>update({...view,zoom:fn(view.zoom)});const setPan=(pan:ViewState['pan'])=>update({...view,pan});const dragging=useRef<{x:number;y:number;px:number;py:number}|null>(null);
 useEffect(()=>{const el=canvas.current;if(!el)return;const observer=new ResizeObserver(([entry])=>{if(entry)setSize({w:entry.contentRect.width,h:entry.contentRect.height});});observer.observe(el);return()=>observer.disconnect();},[]);
 useEffect(()=>{if(!sharedView)setLocalView(defaultView());},[image?.id,sharedView]);
 const rect=image?contain(image.width,image.height,size.w,size.h):{width:0,height:0};
 function startPan(e:ReactPointerEvent<HTMLDivElement>){if(!image||e.button!==1&&!(e.button===0&&e.altKey))return;e.preventDefault();e.currentTarget.setPointerCapture(e.pointerId);dragging.current={x:e.clientX,y:e.clientY,px:pan.x,py:pan.y};}
 return <div ref={canvas} className="image-viewport" onWheel={e=>{if(image)setZoom(z=>clamp(z*Math.exp(-e.deltaY*.002),.25,8));}} onPointerDown={startPan} onPointerMove={e=>{const d=dragging.current;if(d)setPan({x:d.px+e.clientX-d.x,y:d.py+e.clientY-d.y});}} onPointerUp={()=>{dragging.current=null;}} onPointerCancel={()=>{dragging.current=null;}}>
 {image?<><div className="image-transform" style={{width:rect.width,height:rect.height,transform:`translate(${pan.x}px,${pan.y}px) scale(${zoom})`}}><img key={image.id} src={convertFileSrc(fullQuality&&image.fullPath?image.fullPath:image.preview)} alt={image.name} draggable={false} onLoad={()=>onLoaded?.(image.id)}/>{overlay&&<img className="compare-overlay" src={convertFileSrc(fullQuality&&overlay.fullPath?overlay.fullPath:overlay.preview)} alt={overlay.name} style={{clipPath:`inset(0 ${100-split}% 0 0)`}} draggable={false}/>}{children}</div><div className="zoom-tools"><button aria-label={t(language,'zoomOut')} onClick={()=>setZoom(z=>clamp(z/1.2,.25,8))}>−</button><button aria-label={t(language,'resetZoom')} onClick={()=>{update(defaultView());}}>{Math.round(zoom*100)}%</button><button aria-label={t(language,'zoomIn')} onClick={()=>setZoom(z=>clamp(z*1.2,.25,8))}>+</button></div></>:<span className="image-empty">{empty}</span>}</div>;
}
export function ImagePane({title,slot,image,empty,openLabel,cameraLabel,clearLabel,onOpen,onCamera,onClear,onDrop,children,actions,hint,language}:{title:string;slot:Slot;image:ImageInfo|null;empty:string;openLabel:string;cameraLabel:string;clearLabel:string;onOpen:()=>void;onCamera?:()=>void;onClear:()=>void;onDrop:(path:string)=>void;children?:ReactNode;actions?:ReactNode;hint?:string;language:Language}){
 return <section className="panel image-pane" data-slot={slot} onDragOver={e=>{if(e.dataTransfer.types.includes('application/x-doppel-path'))e.preventDefault();}} onDrop={e=>{const path=e.dataTransfer.getData('application/x-doppel-path');if(path){e.preventDefault();onDrop(path);}}}>
 <div className="pane-heading"><h2>{title}</h2><div className="pane-actions">{actions}<button onClick={onOpen}>{openLabel}</button>{onCamera&&<button onClick={onCamera}>{cameraLabel}</button>}{image&&<button aria-label={clearLabel} title={clearLabel} onClick={onClear}>×</button>}</div></div><ImageViewport image={image} empty={empty} language={language}>{children}</ImageViewport>{image&&<div className="image-caption" title={image.name}>{image.name} <span>{image.width} × {image.height}</span></div>}{hint&&<div className="image-hint">{hint}</div>}</section>;
}
