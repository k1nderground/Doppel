from engine.model_paths import development_model_dir
import json
from pathlib import Path
from uuid import uuid4
import numpy as np
import pytest
from engine.catalog import Catalog
from engine.workspace import Workspace
from engine.jobs import process_job,Cancelled
from engine.vision import Engine
from scripts.stage0_benchmark import group_canvas
from engine.vision import read_image

@pytest.fixture(scope='module')
def real_catalog(tmp_path_factory):
    root=Path(__file__).resolve().parents[2];models=development_model_dir(root)
    if not (models/'ghost_1_256.onnx').exists():pytest.skip('Real weights not installed')
    c=Catalog(root/'manifests/models.json',models,tmp_path_factory.mktemp('catalog')/'state.json');c.selected='ghost';c.engine=Engine(models,'ghost','cpu');return c

def test_real_processing_full_preview_partial_and_cancel(tmp_path,real_catalog):
    root=Path(__file__).resolve().parents[2];a=read_image(root/'.local/fixtures/man2.jpg');b=read_image(root/'.local/fixtures/john.png');ws=Workspace(tmp_path/'session');original=ws.store(group_canvas([a,b],2,1920,1080));stock=ws.store(b);engine=real_catalog.engine
    of=ws.detect(engine,original['id'],1)['faces'];sf=ws.detect(engine,stock['id'],1)['faces'];assert len(of)==2 and len(sf)==1
    p={'jobId':str(uuid4()),'mode':'full','originalId':original['id'],'stockId':stock['id'],'revision':1,'bundle':'ghost','groups':[{'sourceFaceId':sf[0]['id'],'targetFaceIds':[of[0]['id']]}],'settings':{'restoration':0,'blend':1,'feather':.12}}
    updates=[];result=process_job(ws,real_catalog,p,updates.append);output=ws.frame(result['image']['id']);frame=ws.frame(original['id']);assert output.shape==frame.shape and np.any(output!=frame);x,y,w,h=map(int,of[1]['bbox']);assert np.array_equal(output[y:y+h,x:x+w],frame[y:y+h,x:x+w]);assert updates[-1]['stage']=='encoding'
    p['mode']='preview';preview=process_job(ws,real_catalog,p,lambda _:None);assert preview['width']==960 and preview['height']==540
    p['jobId']=str(uuid4());(ws.root/f"cancel-{p['jobId']}").touch();with_error=False
    with pytest.raises(Cancelled):process_job(ws,real_catalog,p,lambda _:None)
    p['jobId']=str(uuid4());p['groups'][0]['targetFaceIds'].append(of[0]['id'])
    with pytest.raises(ValueError,match='DUPLICATE_TARGET'):process_job(ws,real_catalog,p,lambda _:None)

def test_five_faces_two_sources_and_four_k(tmp_path,real_catalog):
    import cv2
    from scripts.stage0_benchmark import portrait_canvas
    root=Path(__file__).resolve().parents[2];a=read_image(root/'.local/fixtures/man2.jpg');b=read_image(root/'.local/fixtures/john.png');ws=Workspace(tmp_path/'session');engine=real_catalog.engine
    original=ws.store(group_canvas([a,b],5,1920,1080));stock=ws.store(group_canvas([a,b],2,1920,1080));of=ws.detect(engine,original['id'],1)['faces'];sf=ws.detect(engine,stock['id'],1)['faces'];assert len(of)==5 and len(sf)==2
    p={'jobId':str(uuid4()),'mode':'full','originalId':original['id'],'stockId':stock['id'],'revision':1,'bundle':'ghost','groups':[{'sourceFaceId':sf[0]['id'],'targetFaceIds':[of[1]['id'],of[3]['id']]},{'sourceFaceId':sf[1]['id'],'targetFaceIds':[of[0]['id'],of[2]['id']]}],'settings':{'restoration':0,'blend':1,'feather':.12}}
    result=process_job(ws,real_catalog,p,lambda _:None);output=ws.frame(result['image']['id']);frame=ws.frame(original['id']);assert output.shape==frame.shape
    for f in of[:4]:
        x,y,w,h=map(int,f['bbox']);assert np.any(output[y:y+h,x:x+w]!=frame[y:y+h,x:x+w])
    x,y,w,h=map(int,of[4]['bbox']);assert np.array_equal(output[y:y+h,x:x+w],frame[y:y+h,x:x+w]);
    h,w=a.shape[:2];rotation=cv2.getRotationMatrix2D((w/2,h/2),22,0.84);tilt=cv2.warpAffine(a,rotation,(w,h),borderMode=cv2.BORDER_REPLICATE);big=ws.store(portrait_canvas(tilt,3840,2160));bf=ws.detect(engine,big['id'],2)['faces'];assert len(bf)==1
    p.update(jobId=str(uuid4()),originalId=big['id'],revision=2,groups=[{'sourceFaceId':sf[1]['id'],'targetFaceIds':[bf[0]['id']]}]);result=process_job(ws,real_catalog,p,lambda _:None);assert (result['width'],result['height'])==(3840,2160);assert np.any(ws.frame(result['image']['id'])!=ws.frame(big['id']))

def test_low_memory_fails_before_neural_processing(tmp_path,monkeypatch):
    from types import SimpleNamespace
    ws=Workspace(tmp_path/'session');monkeypatch.setattr('psutil.virtual_memory',lambda:SimpleNamespace(available=0))
    with pytest.raises(RuntimeError,match='RESOURCE_LOW_MEMORY'):process_job(ws,None,{'jobId':str(uuid4())},lambda _:None)
