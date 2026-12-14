from pathlib import Path

import cv2
import numpy as np
import pytest
from PIL import Image

from engine.vision import (Face, RECOGNITION_POINTS, align, composite, image_digest,
                           read_image, soft_face_mask, tensor, unit, validate_frame)

def test_alignment():
    xy=RECOGNITION_POINTS*112+40
    face=Face("f",(40,40,112,112),tuple(map(tuple,xy)),.99)
    frame=np.zeros((200,200,3),np.uint8)
    crop,mat=align(frame,face,112,RECOGNITION_POINTS)
    np.testing.assert_allclose(mat[:,2],[-40,-40],atol=.001)
    assert crop.shape==(112,112,3)

def test_mask_outside_unchanged():
    original=np.full((120,180,3), 17, np.uint8)
    crop=np.full((64,64,3), 240,np.uint8)
    result,mask=composite(original,crop,np.array([[1.,0.,-50.],[0.,1.,-20.]]),soft_face_mask(64))
    assert result.shape==original.shape
    assert np.array_equal(result[mask==0],original[mask==0])
    assert np.any(result[mask>0]!=original[mask>0])
    assert np.array_equal(original,np.full_like(original,17))

def test_decode_exif_orientation(tmp_path:Path):
    path=tmp_path/"test.jpg"; im=Image.new("RGB",(20,30),"red")
    exif=im.getexif();exif[274]=6;im.save(path,exif=exif)
    decoded=read_image(path)
    assert decoded.shape==(20,30,3)
    assert decoded[:,:,2].mean()>240

def test_invalid_image(tmp_path):
    with pytest.raises(ValueError):read_image(tmp_path/"no.jpg")
    with pytest.raises(ValueError):validate_frame(np.zeros((10,10),np.uint8))

def test_tensor_and_unit():
    frame=np.array([[[0,127,255]]],np.uint8)
    t=tensor(frame,(.5,.5,.5),(.5,.5,.5))
    assert t.shape==(1,3,1,1)
    assert t[0,0,0,0]==1 and t[0,2,0,0]==-1
    np.testing.assert_allclose(np.linalg.norm(unit(np.array([3,4],np.float32))),1)
    with pytest.raises(ValueError):unit(np.zeros(4))
    assert image_digest(frame)!=image_digest(np.zeros_like(frame))

def test_mask_bounds():
    a=soft_face_mask(256)
    assert a.min()==0 and a.max()==1
    assert np.all(a[:,0]==0) and np.all(a[0,:]==0)
