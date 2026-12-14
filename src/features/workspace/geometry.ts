export function contain(w:number,h:number,cw:number,ch:number){if(w<=0||h<=0||cw<=0||ch<=0)return {width:0,height:0};const scale=Math.min(cw/w,ch/h);return {width:w*scale,height:h*scale};}
export function imagePoint(x:number,y:number,rect:{left:number;top:number;width:number;height:number},width:number,height:number){if(rect.width<=0||rect.height<=0)return null;return {x:Math.min(width,Math.max(0,(x-rect.left)*width/rect.width)),y:Math.min(height,Math.max(0,(y-rect.top)*height/rect.height))};}
export const clamp=(n:number,min:number,max:number)=>Math.max(min,Math.min(max,n));
