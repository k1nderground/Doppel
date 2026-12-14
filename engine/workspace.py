"""One local workspace. Only generated IDs resolve into the owned session."""
from __future__ import annotations
import hashlib
import json
from pathlib import Path
import uuid
import cv2
from .vision import read_image

class Workspace:
    def __init__(self,root:Path):
        self.root=root;self.root.mkdir(parents=True,exist_ok=True)
    def _id(self,ident:str)->str:
        if not isinstance(ident,str) or len(ident)!=32 or any(c not in '0123456789abcdef' for c in ident):raise ValueError('INVALID_IMAGE_ID')
        return ident
    def frame(self,ident):return read_image(self.root/(self._id(ident)+'.png'))
    def info(self,ident):return json.loads((self.root/(self._id(ident)+'.json')).read_text())
    def store(self,frame,extension='png',name='Image'):
        ident=uuid.uuid4().hex; h,w=frame.shape[:2]; full=self.root/(ident+'.png');preview=self.root/(ident+'-preview.jpg')
        if not cv2.imwrite(str(full),frame,[cv2.IMWRITE_PNG_COMPRESSION,1]):raise RuntimeError('IMAGE_WRITE_FAILED')
        ratio=min(1.,2048/max(h,w));display=cv2.resize(frame,(max(1,round(w*ratio)),max(1,round(h*ratio))),interpolation=cv2.INTER_AREA) if ratio<1 else frame
        if not cv2.imwrite(str(preview),display,[cv2.IMWRITE_JPEG_QUALITY,94]):raise RuntimeError('IMAGE_WRITE_FAILED')
        meta={'id':ident,'width':w,'height':h,'preview':str(preview),'format':extension,'name':name}
        (self.root/(ident+'.json')).write_text(json.dumps(meta,ensure_ascii=False));return meta
    def open(self,path:Path):return self.store(read_image(path),path.suffix.lower().lstrip('.'),path.name)
    def thumbnail(self,path:Path,size:int):
        size=max(64,min(384,int(size)));stat=path.stat();key=hashlib.sha256((str(path)+str(stat.st_size)+str(stat.st_mtime_ns)+str(size)).encode()).hexdigest()
        dest=self.root/(key+'-thumb.jpg')
        if not dest.exists():
            frame=read_image(path);h,w=frame.shape[:2];ratio=min(1.,size/max(h,w));frame=cv2.resize(frame,(max(1,round(w*ratio)),max(1,round(h*ratio))),interpolation=cv2.INTER_AREA) if ratio<1 else frame
            if not cv2.imwrite(str(dest),frame,[cv2.IMWRITE_JPEG_QUALITY,80]):raise RuntimeError('IMAGE_WRITE_FAILED')
        return {'preview':str(dest)}
