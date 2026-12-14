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
