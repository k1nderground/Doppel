import {describe,it,expect} from 'vitest';
import {contain,imagePoint} from './geometry';
describe('image geometry',()=>{it('preserves portrait aspect ratio',()=>expect(contain(100,200,600,300)).toEqual({width:150,height:300}));it('maps displayed image coordinates to original pixels after zoom and pan',()=>{expect(imagePoint(200,150,{left:100,top:50,width:400,height:200},2000,1000)).toEqual({x:500,y:500});expect(imagePoint(-1,500,{left:100,top:50,width:400,height:200},2000,1000)).toEqual({x:0,y:1000});});});
