import {useRef,useState} from 'react';
import type {PointerEvent} from 'react';
import type {Face,Group,Box} from '../../shared/contracts';
import type {ImageInfo,Slot} from '../workspace/types';
import {imagePoint} from '../workspace/geometry';
type Point={x:number;y:number};
export function FaceLayer({slot,image,faces,groups,activeId,roiMode,onSelect,onRemove,onRoi,faceLabel}:{slot:Slot;image:ImageInfo;faces:Face[];groups:Group[];activeId:string|null;roiMode:boolean;onSelect:(id:string)=>void;onRemove:(id:string)=>void;onRoi:(roi:Box)=>void;faceLabel:string}){
 const element=useRef<HTMLDivElement>(null),start=useRef<Point|null>(null);const [region,setRegion]=useState<Box|null>(null);
 const point=(e:PointerEvent<HTMLDivElement>)=>element.current?imagePoint(e.clientX,e.clientY,element.current.getBoundingClientRect(),image.width,image.height):null;
 const box=(a:Point,b:Point):Box=>{const left=Math.floor(Math.min(a.x,b.x)),top=Math.floor(Math.min(a.y,b.y));return [left,top,Math.min(image.width-left,Math.ceil(Math.abs(a.x-b.x))),Math.min(image.height-top,Math.ceil(Math.abs(a.y-b.y)))];};
 const rect=(b:Box)=>({left:`${b[0]/image.width*100}%`,top:`${b[1]/image.height*100}%`,width:`${b[2]/image.width*100}%`,height:`${b[3]/image.height*100}%`});
 return <div ref={element} className={`face-layer ${roiMode?'roi-mode':''}`} onPointerDown={e=>{if(!roiMode||e.button!==0||e.altKey)return;const p=point(e);if(p){e.preventDefault();e.stopPropagation();start.current=p;setRegion([p.x,p.y,0,0]);e.currentTarget.setPointerCapture(e.pointerId);}}} onPointerMove={e=>{if(!start.current)return;const p=point(e);if(p)setRegion(box(start.current,p));}} onPointerUp={e=>{if(!start.current)return;const p=point(e);const a=start.current;start.current=null;setRegion(null);if(p){const b=box(a,p);if(b[2]>=8&&b[3]>=8)onRoi(b);}}} onPointerCancel={()=>{start.current=null;setRegion(null);}}>
 {faces.map((face,index)=>{const g=groups.find(g=>slot==='stock'?g.sourceFaceId===face.id:g.targetFaceIds.includes(face.id));return <button key={face.id} className={`face-box ${g?'assigned':''} ${g?.id===activeId?'active':''}`} aria-label={`${faceLabel} ${index+1}${g?` · ${g.number}`:''}`} data-face-id={face.id} data-group={g?.number} style={{...rect(face.bbox),borderColor:g?.color??'rgba(255,255,255,.82)',color:g?.color??'#fff'}} disabled={roiMode} onClick={e=>{if(!e.altKey&&!roiMode)onSelect(face.id);}} onContextMenu={e=>{e.preventDefault();if(!roiMode)onRemove(face.id);}}>{g&&<span className="face-number" style={{background:g.color}}>{g.number}</span>}</button>;})}
 {region&&<div className="roi-rectangle" style={rect(region)}/>}</div>;
}
