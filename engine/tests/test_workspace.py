from pathlib import Path
import numpy as np
import pytest
from PIL import Image
from engine.workspace import Workspace

def test_workspace_preserves_original_and_dimensions(tmp_path:Path):
    original=tmp_path/'source.jpg';im=Image.new('RGB',(22,36),'red');exif=im.getexif();exif[274]=6;im.save(original,exif=exif);before=original.read_bytes()
    ws=Workspace(tmp_path/'session');info=ws.open(original);assert (info['width'],info['height'])==(36,22);assert ws.frame(info['id']).shape==(22,36,3);assert ws.info(info['id'])==info
    assert original.read_bytes()==before;assert Path(info['preview']).is_file();assert Path(ws.thumbnail(original,100)['preview']).is_file();assert ws.thumbnail(original,100)==ws.thumbnail(original,100)
    with pytest.raises(ValueError):ws.frame('../../source')

def test_real_detection_and_roi_preserve_face_reference(tmp_path):
    from engine.vision import Engine
    root=Path(__file__).resolve().parents[2];models=root/'.local/models';fixture=root/'.local/fixtures/man2.jpg'
    if not (models/'ghost_1_256.onnx').exists() or not fixture.exists():pytest.skip('Real local weights and synthetic fixture not installed')
    ws=Workspace(tmp_path/'session');info=ws.open(fixture);ident=info['id'];engine=Engine(models,'ghost','cpu');result=ws.detect(engine,ident,12)
    assert len(result['faces'])==1;f=result['faces'][0];assert f['imageRevision']==12
    x,y,w,h=f['bbox'];left=max(0,int(x-w*.15));top=max(0,int(y-h*.15));right=min(info['width'],int(x+w*1.15));bottom=min(info['height'],int(y+h*1.15))
    roi=ws.detect(engine,ident,12,[left,top,right-left,bottom-top]);assert len(roi['faces'])==1;assert roi['faces'][0]['id']==f['id'];assert ws.face(ident,f['id']).id==f['id']
    with pytest.raises(ValueError):ws.detect(engine,ident,12,[0,0,999999,999999])
    with pytest.raises(ValueError):ws.face(ident,'fabricated-face')
