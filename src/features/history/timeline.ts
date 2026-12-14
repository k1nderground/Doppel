import type {Assignments} from '../faces/groups';
import type {ImageInfo,Slot} from '../workspace/types';
import type {Settings,ResultSnapshot} from '../processing/useProcessing';
import type {Face,Box} from '../../shared/contracts';
import type {Key} from '../../locales';
export type Snapshot={images:Record<Slot,ImageInfo|null>;faces:Record<Slot,Face[]>;rois:Record<Slot,Box[]>;assignments:Assignments;settings:Settings;bundle:string|null;result:ResultSnapshot|null};
export type HistoryStep={snapshot:Snapshot;label:Key;time:number};
export type Timeline={steps:HistoryStep[];cursor:number};
const MAX=120;
export function signature(s:Snapshot){return JSON.stringify([s.images.original?.id,s.images.stock?.id,s.faces.original.map(f=>[f.id,f.bbox]),s.faces.stock.map(f=>[f.id,f.bbox]),s.rois,s.assignments.groups,s.assignments.activeId,s.assignments.multiple,s.settings,s.bundle,s.result?.data.jobId]);}
export function initialTimeline(snapshot:Snapshot):Timeline{return {steps:[{snapshot,label:'historyStart',time:Date.now()}],cursor:0};}
export function actionFor(before:Snapshot,after:Snapshot):Key{
 if(before.images.original?.id!==after.images.original?.id)return 'historyOriginal';if(before.images.stock?.id!==after.images.stock?.id)return 'historyStock';if(before.bundle!==after.bundle)return 'historyModel';if(before.result?.data.jobId!==after.result?.data.jobId)return after.result?.data.mode==='full'?'historyFull':'historyPreview';if(JSON.stringify(before.settings)!==JSON.stringify(after.settings))return 'historySettings';if(JSON.stringify(before.assignments)!==JSON.stringify(after.assignments))return 'historyGroups';return 'historyDetection';
}
export function appendTimeline(t:Timeline,snapshot:Snapshot):{timeline:Timeline;truncated:boolean}{const current=t.steps[t.cursor]!;if(signature(current.snapshot)===signature(snapshot))return {timeline:{...t,steps:t.steps.map((item,i)=>i===t.cursor?{...item,snapshot}:item)},truncated:false};const next=[...t.steps.slice(0,t.cursor+1),{snapshot,label:actionFor(current.snapshot,snapshot),time:Date.now()}];const truncated=t.cursor<t.steps.length-1||next.length>MAX;const steps=next.slice(-MAX);return {timeline:{steps,cursor:steps.length-1},truncated};}
export function go(t:Timeline,index:number):Timeline{return !Number.isInteger(index)||index<0||index>=t.steps.length?t:{...t,cursor:index};}
export function replaceCurrent(t:Timeline,snapshot:Snapshot):Timeline{return {...t,steps:t.steps.map((s,i)=>i===t.cursor?{...s,snapshot}:s)};}
export function referencedIds(t:Timeline){const ids=new Set<string>();for(const step of t.steps){for(const image of Object.values(step.snapshot.images))if(image)ids.add(image.id);if(step.snapshot.result){ids.add(step.snapshot.result.data.image.id);ids.add(step.snapshot.result.original.id);}}return [...ids];}
