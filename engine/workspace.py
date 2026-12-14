"""One local workspace. Only generated IDs resolve into the owned session."""
from __future__ import annotations
import hashlib
import json
from pathlib import Path
import uuid
from collections import OrderedDict
from dataclasses import asdict,replace
import cv2
from .vision import read_image, validate_frame

class Workspace:
    def __init__(self,root:Path):
        self.root=root;self.root.mkdir(parents=True,exist_ok=True)
        self.frames=OrderedDict();self.faces=OrderedDict();self.cache_bytes=0
    def _id(self,ident:str)->str:
        if not isinstance(ident,str) or len(ident)!=32 or any(c not in '0123456789abcdef' for c in ident):raise ValueError('INVALID_IMAGE_ID')
        return ident
    def _cache(self,ident,frame):
        if ident in self.frames:self.cache_bytes-=self.frames.pop(ident).nbytes
        self.frames[ident]=frame;self.cache_bytes+=frame.nbytes
        while self.cache_bytes>256*1024**2 or len(self.frames)>4:
            _,item=self.frames.popitem(last=False);self.cache_bytes-=item.nbytes
    def frame(self,ident):
        self._id(ident)
        if ident in self.frames:self.frames.move_to_end(ident);return self.frames[ident]
        frame=cv2.imread(str(self.root/(ident+'.png')),cv2.IMREAD_COLOR);validate_frame(frame);self._cache(ident,frame);return frame
    def reset_faces(self):self.faces.clear()
    def detect(self,engine,ident,revision,roi=None):
        frame=self.frame(ident)
        if type(revision) is not int or revision<0:raise ValueError('INVALID_REVISION')
        if roi is not None:
            if not isinstance(roi,list) or len(roi)!=4 or any(type(v) is not int for v in roi):raise ValueError('INVALID_ROI')
            roi=tuple(roi)
        detected=engine.detect(frame,roi)
        if roi is None:merged=list(detected)
        else:
            merged=list(self.faces.get(ident,()))
            for new in detected:
                match=next((i for i,old in enumerate(merged) if overlap(old.bbox,new.bbox)>.45),None)
                if match is None:merged.append(new)
                else:merged[match]=replace(new,id=merged[match].id)
        merged.sort(key=lambda f:(f.bbox[0],f.bbox[1]));self.faces[ident]=tuple(merged);self.faces.move_to_end(ident)
        while len(self.faces)>32:self.faces.popitem(last=False)
        return {'faces':[dict(asdict(face),imageRevision=revision) for face in merged],'imageId':ident,'revision':revision}
    def face(self,ident,face_id):
        self._id(ident)
        for face in self.faces.get(ident,()):
            if face.id==face_id:return face
        raise ValueError('UNKNOWN_FACE')
    def info(self,ident):return json.loads((self.root/(self._id(ident)+'.json')).read_text())
    def store(self,frame,extension='png',name='Image'):
        ident=uuid.uuid4().hex; h,w=frame.shape[:2]; full=self.root/(ident+'.png');preview=self.root/(ident+'-preview.jpg')
        if not cv2.imwrite(str(full),frame,[cv2.IMWRITE_PNG_COMPRESSION,1]):raise RuntimeError('IMAGE_WRITE_FAILED')
        ratio=min(1.,2048/max(h,w));display=cv2.resize(frame,(max(1,round(w*ratio)),max(1,round(h*ratio))),interpolation=cv2.INTER_AREA) if ratio<1 else frame
        if not cv2.imwrite(str(preview),display,[cv2.IMWRITE_JPEG_QUALITY,94]):raise RuntimeError('IMAGE_WRITE_FAILED')
        meta={'id':ident,'width':w,'height':h,'preview':str(preview),'format':extension,'name':name}
        (self.root/(ident+'.json')).write_text(json.dumps(meta,ensure_ascii=False));self._cache(ident,frame);return meta
    def open(self,path:Path):return self.store(read_image(path),path.suffix.lower().lstrip('.'),path.name)
    def thumbnail(self,path:Path,size:int):
        size=max(64,min(384,int(size)));stat=path.stat();key=hashlib.sha256((str(path)+str(stat.st_size)+str(stat.st_mtime_ns)+str(size)).encode()).hexdigest()
        dest=self.root/(key+'-thumb.jpg')
        if not dest.exists():
            frame=read_image(path);h,w=frame.shape[:2];ratio=min(1.,size/max(h,w));frame=cv2.resize(frame,(max(1,round(w*ratio)),max(1,round(h*ratio))),interpolation=cv2.INTER_AREA) if ratio<1 else frame
            if not cv2.imwrite(str(dest),frame,[cv2.IMWRITE_JPEG_QUALITY,80]):raise RuntimeError('IMAGE_WRITE_FAILED')
        return {'preview':str(dest)}


def overlap(a,b):
    ax,ay,aw,ah=a;bx,by,bw,bh=b
    inter=max(0,min(ax+aw,bx+bw)-max(ax,bx))*max(0,min(ay+ah,by+bh)-max(ay,by))
    union=aw*ah+bw*bh-inter
    return inter/union if union>0 else 0.
