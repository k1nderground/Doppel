import {describe,expect,it} from 'vitest';
import {appendTimeline,go,initialTimeline,referencedIds} from './timeline';
import type {Snapshot} from './timeline';
import {emptyAssignments,selectSource} from '../faces/groups';
import {defaultSettings} from '../processing/useProcessing';
const initial:Snapshot={images:{original:null,stock:null},faces:{original:[],stock:[]},rois:{original:[],stock:[]},assignments:emptyAssignments(),settings:defaultSettings,bundle:'ghost',result:null};
const withImage=(id:string):Snapshot=>({...initial,images:{...initial.images,original:{id,width:10,height:10,name:id,format:'png',preview:id}}});
describe('session history',()=>{it('undo, redo and branch truncation keep only referenced assets',()=>{let t=initialTimeline(initial);t=appendTimeline(t,withImage('a')).timeline;t=appendTimeline(t,withImage('b')).timeline;expect(referencedIds(t)).toEqual(['a','b']);t=go(t,1);expect(t.steps[t.cursor]!.snapshot.images.original?.id).toBe('a');expect(go(t,2).cursor).toBe(2);const branch=appendTimeline(t,withImage('c'));expect(branch.truncated).toBe(true);expect(referencedIds(branch.timeline)).toEqual(['a','c']);expect(branch.timeline.steps).toHaveLength(3);});it('deduplicates unchanged snapshots but records groups',()=>{let t=initialTimeline(initial);t=appendTimeline(t,initial).timeline;expect(t.steps).toHaveLength(1);t=appendTimeline(t,{...initial,assignments:selectSource(initial.assignments,'s')}).timeline;expect(t.steps).toHaveLength(2);expect(t.steps[1]?.label).toBe('historyGroups');});});
