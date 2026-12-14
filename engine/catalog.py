"""Verified local catalog. Paths and URLs come exclusively from the shipped manifest."""
from __future__ import annotations
import hashlib
import json
from pathlib import Path
import urllib.request
import urllib.parse
import os
import time
import numpy as np
from .vision import Engine

class Catalog:
    def __init__(self,manifest:Path,models:Path,state:Path):
        data=json.loads(manifest.read_text());self.models=models;self.state=state
        self.assets={a['id']:a for a in data['assets']};self.bundles={b['id']:b for b in data['bundles']}
        self.default=data['defaultBundle'];self.cache={};self.engine=None;self.provider=None
        self.selected=None
        self.models.mkdir(parents=True,exist_ok=True);self.state.parent.mkdir(parents=True,exist_ok=True)
        for a in self.assets.values():
            if Path(a['filename']).name!=a['filename'] or not a['filename'].endswith('.onnx') or len(a['sha256'])!=64:
                raise ValueError('INVALID_MANIFEST')
            u=urllib.parse.urlparse(a['url'])
            if u.scheme!='https' or u.hostname not in ('github.com','media.githubusercontent.com'):
                raise ValueError('INVALID_MANIFEST')
        try:
            saved=json.loads(state.read_text()).get('selected')
            if saved in self.bundles and self.complete(saved):self.selected=saved
        except (OSError,ValueError,TypeError):pass
    def verify(self,ident:str, path:Path|None=None)->bool:
        a=self.assets[ident];p=path or self.models/a['filename']
        try:
            st=p.stat()
            if p.is_symlink() or not p.is_file() or st.st_size!=a['bytes']:return False
            key=(str(p),st.st_size,st.st_mtime_ns,st.st_ino)
            if self.cache.get(ident)==key:return True
            with p.open('rb') as f:actual=hashlib.file_digest(f,'sha256').hexdigest()
            if actual!=a['sha256']:return False
            self.cache[ident]=key;return True
        except OSError:return False
    def _commit(self,ident,part):
        target=self.models/self.assets[ident]['filename'];backup=target.with_suffix('.previous')
        if target.is_symlink() or backup.is_symlink():raise RuntimeError('MODEL_PATH_INVALID')
        if target.exists():os.replace(target,backup)
        try:os.replace(part,target)
        except OSError:
            if backup.exists():os.replace(backup,target)
            raise
        self.cache.pop(ident,None)
    def available(self,ident):
        target=self.models/self.assets[ident]['filename'];backup=target.with_suffix('.previous');staging=target.with_suffix('.rollback')
        if target.is_symlink() or backup.is_symlink() or staging.is_symlink():return False
        if self.verify(ident):
            if staging.exists() and not backup.exists():os.replace(staging,backup)
            elif staging.exists():staging.unlink()
            return True
        if staging.exists() and not target.exists() and self.verify(ident,staging):
            os.replace(staging,target);self.cache.pop(ident,None);return self.verify(ident)
        if staging.exists() and not target.exists() and self.verify(ident,backup):
            os.replace(backup,target);os.replace(staging,backup);self.cache.pop(ident,None);return self.verify(ident)
        if staging.exists() or not backup.exists() or not self.verify(ident,backup):return False
        # When a previous signed application manifest is restored, recover its verified old weight without network.
        try:
            if target.exists():os.replace(target,staging)
            os.replace(backup,target)
            if staging.exists():os.replace(staging,backup)
            self.cache.pop(ident,None);return self.verify(ident)
        except OSError:
            if not target.exists() and staging.exists():os.replace(staging,target)
            return False
    def complete(self,bundle):return all(self.available(a) for a in self.bundles[bundle]['components'])
    def listing(self):
        result=[]
        for b in self.bundles.values():
            installed=[a for a in b['components'] if self.available(a)]
            unique=set(b['components'])-set().union(*(set(other['components']) for other in self.bundles.values() if other['id']!=b['id']))
            result.append({'id':b['id'],'name':b['name'],'version':b['version'],'bytes':sum(self.assets[a]['bytes'] for a in b['components']),
              'installedBytes':sum(self.assets[a]['bytes'] for a in installed),'status':'ready' if len(installed)==len(b['components']) else 'partial' if unique.intersection(installed) else 'missing',
              'selected':b['id']==self.selected,'provider':self.provider if b['id']==self.selected else None,
              'restoration':all(self.available(a) for a in b['optional']),'restorationBytes':sum(self.assets[a]['bytes'] for a in b['optional'])})
        return {'bundles':result,'selected':self.selected,'default':self.default}
    def save(self):
        temp=self.state.with_suffix('.tmp');temp.write_text(json.dumps({'selected':self.selected}));os.replace(temp,self.state)
    def download(self,ident,progress):
        if self.available(ident):return
        a=self.assets[ident];final=self.models/a['filename'];part=final.with_suffix('.part')
        # Never follow symlinks or overwrite a model before verifying the new file.
        if part.is_symlink() or final.is_symlink():raise RuntimeError('MODEL_PATH_INVALID')
        if part.exists() and part.stat().st_size==a['bytes'] and self.verify(ident,part):self._commit(ident,part);return
        have=part.stat().st_size if part.exists() else 0
        if have>=a['bytes']:
            part.unlink();have=0
        headers={'User-Agent':'Doppel/1.0','Accept':'application/octet-stream'}
        if have:headers['Range']=f'bytes={have}-'
        with urllib.request.urlopen(urllib.request.Request(a['url'],headers=headers),timeout=30) as response:
            redirect=urllib.parse.urlparse(response.geturl())
            if redirect.scheme!='https' or redirect.hostname not in ('github.com','media.githubusercontent.com','release-assets.githubusercontent.com','objects.githubusercontent.com'):raise RuntimeError('MODEL_INSECURE_REDIRECT')
            if have and response.status!=206:have=0
            if have and not response.headers.get('Content-Range','').startswith(f'bytes {have}-'):raise RuntimeError('MODEL_RANGE_INVALID')
            with part.open('ab' if have else 'wb') as f:
                last=0.
                while chunk:=response.read(1024*1024):
                    have+=len(chunk)
                    if have>a['bytes']:raise RuntimeError('MODEL_SIZE_INVALID')
                    f.write(chunk)
                    if time.monotonic()-last>.2:progress({'asset':ident,'bytes':have,'total':a['bytes']});last=time.monotonic()
                f.flush();os.fsync(f.fileno())
        if not self.verify(ident,part):raise RuntimeError('MODEL_INTEGRITY')
        self._commit(ident,part);progress({'asset':ident,'bytes':have,'total':a['bytes']})
    def install(self,bundle,restoration,progress):
        b=self.bundles[bundle]
        for a in b['components']+(b['optional'] if restoration else []):self.download(a,progress)
        return self.listing()
    def select(self,bundle):
        if not self.complete(bundle):raise RuntimeError('MODEL_NOT_READY')
        # Avoid having two large inference bundles live at the same time.
        self.engine=None;self.provider=None
        for provider in (self.bundles[bundle]['preferredProvider'],'cpu'):
            try:
                e=Engine(self.models,bundle,provider)
                dims={n.name:np.zeros([1,3,256,256] if len(n.shape)==4 else [1,512],dtype=np.float32) for n in e.swapper.get_inputs()}
                result=e.swapper.run(None,dims)[0]
                if not np.isfinite(result).all():raise RuntimeError('INVALID_MODEL_OUTPUT')
                self.engine=e;self.provider=provider;self.selected=bundle;self.save();return self.listing()
            except Exception:continue
        raise RuntimeError('MODEL_INITIALIZATION_FAILED')
    def remove(self,bundle):
        b=self.bundles[bundle]
        if self.selected==bundle:self.engine=None;self.selected=None;self.provider=None;self.save()
        protected=set()
        for other in self.bundles:
            if other!=bundle and self.complete(other):protected.update(self.bundles[other]['components']+self.bundles[other]['optional'])
        for ident in set(b['components']+b['optional'])-protected:
            p=self.models/self.assets[ident]['filename']
            if p.exists() and not p.is_symlink():p.unlink()
            part=p.with_suffix('.part')
            if part.exists() and not part.is_symlink():part.unlink()
            backup=p.with_suffix('.previous')
            if backup.exists() and not backup.is_symlink():backup.unlink()
            self.cache.pop(ident,None)
        return self.listing()
