from engine.model_paths import development_model_dir
import json
import hashlib
from pathlib import Path
import pytest
from engine.catalog import Catalog

def test_catalog_integrity_and_shared_removal(tmp_path):
    models=tmp_path/'models';models.mkdir()
    assets=[]
    for name in ('shared','one','two'):
        b=name.encode();p=models/(name+'.onnx');p.write_bytes(b)
        assets.append({'id':name,'filename':p.name,'bytes':len(b),'sha256':hashlib.sha256(b).hexdigest(),'url':'https://github.com/example/releases/download/v1/'+p.name})
    manifest=tmp_path/'manifest.json';manifest.write_text(json.dumps({'assets':assets,'defaultBundle':'one','bundles':[{'id':i,'name':i,'version':'1','components':['shared',i],'optional':[],'preferredProvider':'cpu'} for i in ('one','two')]}))
    c=Catalog(manifest,models,tmp_path/'state.json');assert c.complete('one') and c.complete('two')
    c.remove('one');assert not (models/'one.onnx').exists() and c.complete('two')
    (models/'two.onnx').write_bytes(b'bad');assert not c.complete('two')
    with pytest.raises(RuntimeError,match='MODEL_NOT_READY'):c.select('two')

def test_real_manifest_if_prepared():
    root=Path(__file__).resolve().parents[2]
    models=development_model_dir(root)
    if not (models/'ghost_1_256.onnx').exists():pytest.skip('Real local weights not installed')
    import tempfile
    with tempfile.TemporaryDirectory() as d:
        c=Catalog(root/'manifests/models.json',models,Path(d)/'state.json');assert c.complete('ghost') and c.complete('simswap');assert c.verify('gfpgan_1.4.onnx')

def test_model_offline_corruption_and_version_rollback(tmp_path,monkeypatch):
    import urllib.error
    models=tmp_path/'models';models.mkdir();file=models/'model.onnx';old=b'old-weight';new=b'new-weight';file.write_bytes(old)
    path=tmp_path/'manifest.json'
    def manifest(content):
        path.write_text(json.dumps({'assets':[{'id':'one','filename':'model.onnx','bytes':len(content),'sha256':hashlib.sha256(content).hexdigest(),'url':'https://github.com/example/releases/download/v1/model.onnx'}],'defaultBundle':'one','bundles':[{'id':'one','name':'one','version':'1','components':['one'],'optional':[],'preferredProvider':'cpu'}]}));return Catalog(path,models,tmp_path/'state.json')
    c=manifest(old)
    def disconnected(*args,**kwargs):raise urllib.error.URLError('offline')
    monkeypatch.setattr('urllib.request.urlopen',disconnected);assert c.install('one',False,lambda _:None)['bundles'][0]['status']=='ready'
    c=manifest(new)
    with pytest.raises(urllib.error.URLError):c.download('one',lambda _:None)
    assert file.read_bytes()==old
    part=file.with_suffix('.part');part.write_bytes(new);c.download('one',lambda _:None);assert file.read_bytes()==new and file.with_suffix('.previous').read_bytes()==old
    c=manifest(old);assert c.complete('one');assert file.read_bytes()==old and file.with_suffix('.previous').read_bytes()==new
