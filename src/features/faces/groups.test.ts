import {describe,it,expect} from 'vitest';
import {assignTarget,emptyAssignments,invalidate,removeSource,removeTarget,selectSource,setMultiple,validAssignments} from './groups';
const assign=(s:ReturnType<typeof emptyAssignments>,id:string,confirmed=false)=>{const r=assignTarget(s,id,confirmed);if(r.type!=='applied')throw new Error(r.type);return r.state;};
describe('face group transitions',()=>{
 it('requires active stock group',()=>expect(assignTarget(emptyAssignments(),'a')).toEqual({type:'no-active'}));
 it('select creates one group, reselect activates without duplication',()=>{let s=selectSource(emptyAssignments(),'stock-a');s=selectSource(s,'stock-b');s=selectSource(s,'stock-a');expect(s.groups).toHaveLength(2);expect(s.activeId).toBe('group-1');});
 it('single target replacement requires explicit consent',()=>{const s=assign(selectSource(emptyAssignments(),'a'),'x');expect(assignTarget(s,'y').type).toBe('conflict');expect(assign(s,'y',true).groups[0]!.targetFaceIds).toEqual(['y']);});
 it('moves target between groups only after confirmation',()=>{let s=assign(selectSource(emptyAssignments(),'a'),'x');s=selectSource(s,'b');expect(assignTarget(s,'x')).toMatchObject({type:'conflict',replaceGroup:1});s=assign(s,'x',true);expect(s.groups.map(g=>g.targetFaceIds)).toEqual([[],['x']]);});
 it('multiple mode supports one-to-many and refuses implicit collapse',()=>{let s=setMultiple(selectSource(emptyAssignments(),'a'),true)!;s=assign(assign(s,'x'),'y');expect(s.groups[0]!.targetFaceIds).toEqual(['x','y']);expect(setMultiple(s,false)).toBeNull();expect(setMultiple(s,false,true)!.groups[0]!.targetFaceIds).toEqual(['x']);});
 it('removes target and source assignment cascades',()=>{let s=assign(selectSource(emptyAssignments(),'a'),'x');s=selectSource(s,'b');s=assign(s,'y');s=removeTarget(s,'x');expect(s.groups[0]!.targetFaceIds).toEqual([]);s=removeSource(s,'b');expect(s.groups).toHaveLength(1);expect(s.activeId).toBe('group-1');expect(validAssignments(s)).toBe(false);});
 it('invalidating original preserves source groups; stock and model clear them',()=>{const s=assign(selectSource(emptyAssignments(),'a'),'x');expect(invalidate(s,'original').groups[0]!.targetFaceIds).toEqual([]);expect(invalidate(s,'stock').groups).toEqual([]);expect(invalidate(s,'model').groups).toEqual([]);});
});
