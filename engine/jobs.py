"""Validated real processing of selected faces with cooperative cancellation."""
from __future__ import annotations
from dataclasses import replace
from pathlib import Path
from time import perf_counter
from uuid import UUID
import math
import cv2
import numpy as np
import psutil
from .vision import Face

class Cancelled(RuntimeError):pass

def _number(settings,key,default,low,high):
    value=settings.get(key,default)
    if type(value) not in (int,float) or not math.isfinite(value) or not low<=value<=high:raise ValueError('INVALID_SETTINGS')
    return float(value)
def _scaled(face:Face,sx:float,sy:float)->Face:
    x,y,w,h=face.bbox
    return replace(face,bbox=(x*sx,y*sy,w*sx,h*sy),landmarks=tuple((a*sx,b*sy) for a,b in face.landmarks))

def process_job(workspace,catalog,params,progress):
    start=perf_counter();job_id=str(UUID(params['jobId']));cancel=workspace.root/f'cancel-{job_id}'
    def check():
        if cancel.exists():raise Cancelled('JOB_CANCELLED')
    def report(stage,done=0,total=0):progress({'stage':stage,'done':done,'total':total,'elapsedMs':round((perf_counter()-start)*1000)})
    check();report('preparing')
    if psutil.virtual_memory().available<256*1024**2:
        workspace.release_cache()
        if psutil.virtual_memory().available<256*1024**2:raise RuntimeError('RESOURCE_LOW_MEMORY')
    mode=params.get('mode');original_id=params['originalId'];stock_id=params['stockId'];revision=params['revision']
    if mode not in ('preview','full') or type(revision) is not int or revision<0:raise ValueError('INVALID_JOB')
    if catalog.selected!=params.get('bundle') or catalog.engine is None:raise RuntimeError('MODEL_NOT_READY')
    groups=params.get('groups')
    if not isinstance(groups,list) or not 1<=len(groups)<=50:raise ValueError('INVALID_GROUPS')
    settings=params.get('settings',{})
    if not isinstance(settings,dict):raise ValueError('INVALID_SETTINGS')
    feather=_number(settings,'feather',.12,.03,.35);blend=_number(settings,'blend',1,0,1);restoration=_number(settings,'restoration',0,0,1);color=settings.get('colorCorrection',False)
    if type(color) is not bool:raise ValueError('INVALID_SETTINGS')
    if restoration and not catalog.available('gfpgan_1.4.onnx'):raise RuntimeError('MODEL_NOT_READY')
    if mode=='preview':restoration=0. # preview deliberately excludes optional restoration, shown in UI
    engine=catalog.engine
    target_ids=set();source_ids=set();mapping=[]
    for group in groups:
        source_id=group['sourceFaceId'];targets=group['targetFaceIds']
        if source_id in source_ids or not isinstance(targets,list) or len(targets)>50:raise ValueError('INVALID_GROUPS')
        source_ids.add(source_id)
        source=workspace.face(stock_id,source_id)
        for target in targets:
            if target in target_ids:raise ValueError('DUPLICATE_TARGET')
            target_ids.add(target);mapping.append((source,workspace.face(original_id,target)))
    if not 1<=len(mapping)<=50:raise ValueError('INVALID_GROUPS')
    decode_start=perf_counter();original=workspace.frame(original_id);stock=workspace.frame(stock_id);h,w=original.shape[:2];frame=original
    if mode=='preview':
        ratio=min(1.,960/w,960/h)
        if ratio<1:frame=cv2.resize(original,(max(1,round(w*ratio)),max(1,round(h*ratio))),interpolation=cv2.INTER_AREA)
    fh,fw=frame.shape[:2];sx=fw/w;sy=fh/h
    protected=np.zeros((fh,fw),dtype=bool)
    for f in workspace.faces.get(original_id,()):
        if f.id in target_ids:continue
        x,y,bw,bh=_scaled(f,sx,sy).bbox;protected[max(0,math.floor(y)):min(fh,math.ceil(y+bh)),max(0,math.floor(x)):min(fw,math.ceil(x+bw))]=True
    decode_ms=(perf_counter()-decode_start)*1000
    result=frame.copy();embeddings={};embed_ms=0.;swap_ms=0.
    for index,(source,target) in enumerate(mapping):
        check();report('embedding',index,len(mapping));t=perf_counter()
        if source.id not in embeddings:embeddings[source.id]=engine.identity(stock,source)
        embed_ms+=(perf_counter()-t)*1000
        check();report('swapping',index,len(mapping));t=perf_counter()
        swapped,mask=engine.swap(frame,_scaled(target,sx,sy),embeddings[source.id],restoration,feather,blend,color)
        # Every target is inferred from the unmodified original. Other detections are protected.
        region=(mask>0)&~protected;result[region]=swapped[region];swap_ms+=(perf_counter()-t)*1000
        check();report('swapping',index+1,len(mapping))
    check();report('encoding',len(mapping),len(mapping));t=perf_counter()
    name=workspace.info(original_id)['name'];ext=workspace.info(original_id)['format'];meta=workspace.store(result,ext,name,kind='result',mode=mode)
    if cancel.exists():
        workspace.discard(meta['id'])
        raise Cancelled('JOB_CANCELLED')
    encode_ms=(perf_counter()-t)*1000
    return {'jobId':job_id,'revision':revision,'image':meta,'mode':mode,'width':fw,'height':fh,'timings':{'decode':round(decode_ms,2),'embedding':round(embed_ms,2),'swap':round(swap_ms,2),'encode':round(encode_ms,2),'total':round((perf_counter()-start)*1000,2)},'restorationUsed':restoration>0}
