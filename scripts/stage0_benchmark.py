#!/usr/bin/env python3
"""Measure a real, local model bundle with synthetic images.

Run each backend separately so their sessions don't compete for memory.
No personal images or model weights are sent anywhere.
"""
from __future__ import annotations

import argparse
import json
import platform
import resource
import statistics
import subprocess
import threading
import time
from pathlib import Path

import cv2
import numpy as np
import onnxruntime as ort
import psutil

from engine.vision import Engine, Face, read_image, unit
from engine.model_paths import development_model_dir

def now() -> float:
    return time.perf_counter()

def timed(fn):
    start=now(); value=fn()
    return value,(now()-start)*1000

def portrait_canvas(image: np.ndarray, width: int, height: int) -> np.ndarray:
    h,w=image.shape[:2]
    scale=min(height*.95/h,width*.9/w)
    small=cv2.resize(image,(round(w*scale),round(h*scale)),interpolation=cv2.INTER_AREA if scale<1 else cv2.INTER_CUBIC)
    canvas=np.full((height,width,3), (54,57,58), np.uint8)
    y=(height-small.shape[0])//2; x=(width-small.shape[1])//2
    canvas[y:y+small.shape[0],x:x+small.shape[1]]=small
    return canvas

def scaled_face(face: Face, factor: float) -> Face:
    return Face(face.id,tuple(x*factor for x in face.bbox),
                tuple((x*factor,y*factor) for x,y in face.landmarks),face.score)

def stats(values):
    return {"n":len(values),"median_ms":round(statistics.median(values),2),
            "p95_ms":round(float(np.percentile(values,95)),2),"max_ms":round(max(values),2)}

def measure(engine, frame, selected, encoding, warm=3, repeats=20):
    def operation():
        out=frame
        coverage=np.zeros(frame.shape[:2],dtype=bool)
        for face in selected:
            out, mask = engine.swap(out,face,encoding)
            coverage |= mask>0
        ok, data = cv2.imencode(".png",out,[cv2.IMWRITE_PNG_COMPRESSION,1])
        if not ok:
            raise RuntimeError("Unable to encode result")
        return out, coverage, data
    for _ in range(warm):
        operation()
    values=[]
    for _ in range(repeats):
        result,ms=timed(operation);values.append(ms)
    out,coverage,data=result
    assert out.shape==frame.shape
    assert np.array_equal(out[~coverage],frame[~coverage])
    assert np.any(out[coverage]!=frame[coverage])
    return stats(values),out,coverage,data

def group_canvas(images, count, width, height):
    canvas=np.full((height,width,3),(54,57,58),np.uint8)
    slot=width//count
    for i in range(count):
        img=images[i%len(images)];h,w=img.shape[:2];s=min(slot*.94/w,height*.9/h)
        img=cv2.resize(img,(round(w*s),round(h*s)),interpolation=cv2.INTER_AREA)
        x=i*slot+(slot-img.shape[1])//2;y=(height-img.shape[0])//2
        canvas[y:y+img.shape[0],x:x+img.shape[1]]=img
    return canvas

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--models",type=Path,default=development_model_dir(Path.cwd()))
    parser.add_argument("--original",type=Path,default=Path(".local/fixtures/man2.jpg"))
    parser.add_argument("--stock",type=Path,default=Path(".local/fixtures/john.png"))
    parser.add_argument("--bundle",choices=("ghost","simswap"),required=True)
    parser.add_argument("--provider",choices=("cpu","coreml"),required=True)
    parser.add_argument("--output",type=Path,default=Path("reports/stage0"))
    parser.add_argument("--extended",action="store_true")
    args=parser.parse_args()
    args.output.mkdir(parents=True,exist_ok=True)
    pref=args.bundle+"-"+args.provider
    process=psutil.Process()
    mem=[process.memory_info().rss]; stop=threading.Event()
    def sample():
        while not stop.wait(.05):
            mem.append(process.memory_info().rss)
    monitor=threading.Thread(target=sample,daemon=True);monitor.start()
    start=now()
    try:
        raw,decode_ms=timed(lambda:read_image(args.original))
        source,stock_decode_ms=timed(lambda:read_image(args.stock))
        frame=portrait_canvas(raw,1920,1080)
        e,load_ms=timed(lambda:Engine(args.models,args.bundle,args.provider))
        (f1,f2),detect_ms=timed(lambda:(e.detect(frame),e.detect(source)))
        if len(f1)!=1 or len(f2)!=1:
            raise RuntimeError(f"Expected one synthetic face in each image; got {len(f1)}/{len(f2)}")
        target,stock=f1[0],f2[0]
        enc,embed_ms=timed(lambda:e.identity(source,stock))
        out1,cold_swap_ms=timed(lambda:e.swap(frame,target,enc))
        full,result,coverage,_=measure(e,frame,(target,),enc)
        preview=cv2.resize(frame,(960,540),interpolation=cv2.INTER_AREA)
        prev,_,_,_=measure(e,preview,(scaled_face(target,.5),),enc)
        identity_source=unit(e.raw_identity(source,stock))
        similarity_before=float(np.vdot(identity_source,unit(e.raw_identity(frame,target))))
        similarity_after=float(np.vdot(identity_source,unit(e.raw_identity(result,target))))
        cv2.imwrite(str(args.output/f"{pref}-original.png"),frame)
        cv2.imwrite(str(args.output/f"{pref}-stock.png"),source)
        cv2.imwrite(str(args.output/f"{pref}-result.png"),result)
        record={"bundle":args.bundle,"provider":args.provider,"providers":e.swapper.get_providers(),
                "platform":platform.platform(),"onnxruntime":ort.__version__,"opencv":cv2.__version__,
                "python":platform.python_version(),"ram_bytes":psutil.virtual_memory().total,
                "load_ms":round(load_ms,2),"decode_ms":round(decode_ms+stock_decode_ms,2),
                "detect_ms":round(detect_ms,2),"embed_ms":round(embed_ms,2),"first_swap_ms":round(cold_swap_ms,2),
                "full":full,"preview":prev,"dimensions":[result.shape[1],result.shape[0]],
                "unchanged_outside_mask":True,"changed_pixel_count":int(np.count_nonzero(np.any(result!=frame,axis=2))),
                "similarity_before":round(similarity_before,4),"similarity_after":round(similarity_after,4)}
        if args.extended:
            record["extended"]={}
            big=portrait_canvas(raw,3840,2160)
            faces=e.detect(big)
            if len(faces)!=1: raise RuntimeError("Expected one 4K face")
            record["extended"]["4k"],_,_,_=measure(e,big,faces,enc,warm=1,repeats=5)
            for n in (2,5):
                group=group_canvas((raw,source),n,1920,1080)
                faces=e.detect(group)
                if len(faces)!=n: raise RuntimeError(f"Expected {n} synthetic faces, got {len(faces)}")
                record["extended"][f"{n}_faces"],_,_,_=measure(e,group,faces,enc,warm=1,repeats=5)
                partial,output,mask,_=measure(e,group,faces[:1],enc,warm=1,repeats=3)
                for other in faces[1:]:
                    x,y,w,h=map(int,other.bbox)
                    assert np.array_equal(group[max(0,y):y+h,max(0,x):x+w],output[max(0,y):y+h,max(0,x):x+w])
                record["extended"][f"partial_{n}"]={"unchanged_unselected_faces":True,**partial}
                cv2.imwrite(str(args.output/f"{pref}-partial-{n}.png"),output)
        record["peak_rss_bytes"]=max(mem)
        record["total_s"]=round(now()-start,2)
        (args.output/f"{pref}.json").write_text(json.dumps(record,indent=2)+"\n")
        print(json.dumps(record,indent=2),flush=True)
    finally:
        stop.set();monitor.join()
if __name__=="__main__":
    main()
