"""Local image decode, face landmarks, alignment, and inference adapters.

The numerical preprocessing constants describe documented ONNX inputs, not
borrowed application code. See docs/models.md for provenance and restrictions.
"""
from __future__ import annotations

import hashlib
import io
import os
from collections import OrderedDict
from dataclasses import dataclass
from pathlib import Path
from typing import Final

import cv2
import numpy as np
import onnxruntime as ort
from PIL import Image, ImageCms, ImageOps

Image.MAX_IMAGE_PIXELS = 50_000_000
IMAGE_EXTENSIONS = frozenset({".jpg", ".jpeg", ".png", ".webp", ".tif", ".tiff", ".bmp"})
MAX_BYTES = 100 * 1024**2
RECOGNITION_POINTS = np.array([
    [38.2946, 51.6963], [73.5318, 51.5014], [56.0252, 71.7366],
    [41.5493, 92.3655], [70.7299, 92.2041],
], dtype=np.float32) / 112
SWAP_POINTS = np.array([
    [39.73, 51.138], [72.27, 51.138], [56, 68.493],
    [42.463, 87.01], [69.537, 87.01],
], dtype=np.float32) / 112
BUNDLES: Final = {
    "ghost": ("ghost_1_256.onnx", "crossface_ghost.onnx", (0.5, 0.5, 0.5), (0.5, 0.5, 0.5), False),
    "simswap": ("simswap_256.onnx", "crossface_simswap.onnx", (0.485, 0.456, 0.406), (0.229, 0.224, 0.225), True),
}

@dataclass(frozen=True)
class Face:
    id: str
    bbox: tuple[float, float, float, float]
    landmarks: tuple[tuple[float, float], ...]
    score: float

def read_image(path: Path) -> np.ndarray:
    if path.suffix.lower() not in IMAGE_EXTENSIONS or not path.is_file():
        raise ValueError("Unsupported or missing image")
    if path.stat().st_size > MAX_BYTES:
        raise ValueError("Image exceeds byte limit")
    with Image.open(path) as raw:
        if raw.width * raw.height > Image.MAX_IMAGE_PIXELS:
            raise ValueError("Image exceeds pixel limit")
        im = ImageOps.exif_transpose(raw)
        profile = im.info.get("icc_profile")
        if profile:
            try:
                im = ImageCms.profileToProfile(im.convert("RGB"), ImageCms.ImageCmsProfile(io.BytesIO(profile)),
                                                ImageCms.createProfile("sRGB"), outputMode="RGB")
            except (OSError, ValueError, ImageCms.PyCMSError):
                im = im.convert("RGB")
        else:
            im = im.convert("RGB")
        return cv2.cvtColor(np.asarray(im), cv2.COLOR_RGB2BGR)

def image_digest(frame: np.ndarray) -> str:
    h = hashlib.sha256()
    h.update(str(frame.shape).encode("ascii"))
    h.update(memoryview(np.ascontiguousarray(frame)))
    return h.hexdigest()

def validate_frame(frame: np.ndarray) -> None:
    if not isinstance(frame, np.ndarray) or frame.dtype != np.uint8 or frame.ndim != 3 or frame.shape[2] != 3:
        raise ValueError("Expected uint8 BGR image")
    if min(frame.shape[:2]) < 8 or frame.shape[0] * frame.shape[1] > Image.MAX_IMAGE_PIXELS:
        raise ValueError("Unsupported image dimensions")

def align(frame: np.ndarray, face: Face, size: int, points: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    src = np.asarray(face.landmarks, dtype=np.float32)
    if src.shape != (5, 2) or not np.isfinite(src).all():
        raise ValueError("Invalid face landmarks")
    matrix, _ = cv2.estimateAffinePartial2D(src, points * size, method=cv2.LMEDS)
    if matrix is None or not np.isfinite(matrix).all() or abs(np.linalg.det(matrix[:, :2])) < 1e-10:
        raise ValueError("Unable to align selected face")
    crop = cv2.warpAffine(frame, matrix, (size, size), flags=cv2.INTER_LINEAR, borderMode=cv2.BORDER_REPLICATE)
    return crop, matrix

def tensor(bgr: np.ndarray, mean: tuple[float, ...], std: tuple[float, ...]) -> np.ndarray:
    rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB).astype(np.float32) / np.float32(255)
    rgb = (rgb - np.asarray(mean, dtype=np.float32)) / np.asarray(std, dtype=np.float32)
    return np.ascontiguousarray(rgb.transpose(2, 0, 1)[None])

def unit(v: np.ndarray) -> np.ndarray:
    result = np.asarray(v, dtype=np.float32).reshape(1, -1)
    n = np.linalg.norm(result)
    if not np.isfinite(n) or n < 1e-10:
        raise ValueError("Invalid identity embedding")
    return result / n

def session(path: Path, provider: str, profile: Path | None = None) -> ort.InferenceSession:
    if provider not in {"cpu", "coreml"}:
        raise ValueError("Unsupported execution provider")
    options = ort.SessionOptions()
    options.intra_op_num_threads = min(4, os.cpu_count() or 1)
    options.inter_op_num_threads = 1
    options.execution_mode = ort.ExecutionMode.ORT_SEQUENTIAL
    options.graph_optimization_level = ort.GraphOptimizationLevel.ORT_ENABLE_ALL
    options.log_severity_level = 3
    if profile is not None:
        options.enable_profiling = True
        options.profile_file_prefix = str(profile)
    providers = ["CPUExecutionProvider"]
    if provider == "coreml":
        if "CoreMLExecutionProvider" not in ort.get_available_providers():
            raise RuntimeError("CoreML is unavailable")
        providers = [("CoreMLExecutionProvider", {
            "ModelFormat": "MLProgram",
            "MLComputeUnits": "ALL",
            "RequireStaticInputShapes": "1",
        }), "CPUExecutionProvider"]
    return ort.InferenceSession(str(path), sess_options=options, providers=providers)

def soft_face_mask(size: int, feather: float = 0.12) -> np.ndarray:
    if not 0.03 <= feather <= 0.35:
        raise ValueError("Feather is outside supported range")
    y, x = np.mgrid[0:size, 0:size].astype(np.float32) / size
    radius = np.sqrt(((x - .5) / .37)**2 + ((y - .60) / .44)**2)
    a = np.clip((1.0 - radius) / feather, 0, 1)
    return (a * a * (3 - 2 * a)).astype(np.float32)

def composite(frame: np.ndarray, crop: np.ndarray, matrix: np.ndarray, mask: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """Only alter pixels inside the transformed soft mask. Use bounded ROI."""
    h, w = frame.shape[:2]
    inv = cv2.invertAffineTransform(matrix)
    size = crop.shape[0]
    corners = cv2.transform(np.array([[[0., 0.], [size, 0.], [0., size], [size, size]]]), inv)[0]
    x0 = max(0, int(np.floor(corners[:, 0].min())) - 2)
    y0 = max(0, int(np.floor(corners[:, 1].min())) - 2)
    x1 = min(w, int(np.ceil(corners[:, 0].max())) + 2)
    y1 = min(h, int(np.ceil(corners[:, 1].max())) + 2)
    if x0 >= x1 or y0 >= y1:
        raise ValueError("Face outside image")
    local = inv.copy()
    local[:, 2] -= (x0, y0)
    dims = (x1 - x0, y1 - y0)
    mapped = cv2.warpAffine(crop, local, dims, flags=cv2.INTER_LINEAR, borderMode=cv2.BORDER_REPLICATE)
    a = cv2.warpAffine(mask, local, dims, flags=cv2.INTER_LINEAR, borderMode=cv2.BORDER_CONSTANT).clip(0, 1)
    result = frame.copy()
    region = result[y0:y1, x0:x1]
    selected = a > 0
    region[selected] = np.rint(region[selected] * (1 - a[selected, None]) + mapped[selected] * a[selected, None]).clip(0,255).astype(np.uint8)
    full_mask = np.zeros((h, w), dtype=np.float32)
    full_mask[y0:y1, x0:x1] = a
    return result, full_mask

class Engine:
    """One bounded, reusable model bundle; no network or disk photo cache."""
    def __init__(self, models: Path, bundle: str, provider: str = "cpu", profile: Path | None = None):
        if bundle not in BUNDLES:
            raise ValueError("Unknown model bundle")
        self.models = models
        self.restorer = None
        self.bundle = bundle
        self.provider = provider
        swap_file, conv_file, self.mean, self.std, self.normalize_id = BUNDLES[bundle]
        self.detector = cv2.FaceDetectorYN.create(str(models / "face_detection_yunet_2023mar.onnx"), "", (640,640), 0.75, 0.3, 5000)
        # Embedding and conversion are lightweight CPU work; compare EP for the costly swapper.
        self.recognizer = session(models / "arcface_w600k_r50.onnx", "cpu")
        self.converter = session(models / conv_file, "cpu")
        self.swapper = session(models / swap_file, provider, profile)
        self.faces: OrderedDict[str, tuple[Face, ...]] = OrderedDict()
        self.embeddings: OrderedDict[tuple[str,str], np.ndarray] = OrderedDict()
        self.mask = soft_face_mask(256)

    def detect(self, frame: np.ndarray, roi: tuple[int,int,int,int] | None = None) -> tuple[Face, ...]:
        validate_frame(frame)
        digest = image_digest(frame)
        key = digest + (str(roi) if roi is not None else "")
        if key in self.faces:
            self.faces.move_to_end(key)
            return self.faces[key]
        h,w = frame.shape[:2]
        x,y,rw,rh = roi or (0,0,w,h)
        if not (0 <= x < w and 0 <= y < h and rw >= 8 and rh >= 8 and x+rw <= w and y+rh <= h):
            raise ValueError("Invalid face region")
        sub = frame[y:y+rh, x:x+rw]
        scale = min(640 / rw, 640 / rh)
        sw,sh = max(1,round(rw*scale)),max(1,round(rh*scale))
        padded = np.zeros((640,640,3), dtype=np.uint8)
        padded[:sh,:sw] = cv2.resize(sub,(sw,sh), interpolation=cv2.INTER_AREA if scale<1 else cv2.INTER_LINEAR)
        self.detector.setInputSize((640,640))
        _, found = self.detector.detect(padded)
        all_faces: list[Face] = []
        if found is not None:
            rows = sorted(found, key=lambda a: (float(a[0]), float(a[1]), -float(a[-1])))
            for row in rows:
                bx,by,bw,bh = row[:4]/scale
                if bx+bw/2>rw or by+bh/2>rh:
                    continue
                xy = row[4:14].reshape(5,2)/scale + np.array([x,y],dtype=np.float32)
                # Detector emits right-eye, left-eye, nose, right-mouth, left-mouth
                # from subject's perspective; enforce left-to-right image ordering.
                eyes = sorted(xy[:2],key=lambda p:p[0]); mouth=sorted(xy[3:],key=lambda p:p[0])
                xy=np.array([eyes[0],eyes[1],xy[2],mouth[0],mouth[1]])
                geometry_id=hashlib.sha256(np.round(xy,1).astype(np.float32).tobytes()).hexdigest()[:12]
                all_faces.append(Face(f"{digest[:12]}-{geometry_id}",(float(bx+x),float(by+y),float(bw),float(bh)),
                                      tuple(tuple(map(float,p)) for p in xy),float(row[14])))
        result = tuple(all_faces)
        self.faces[key]=result
        while len(self.faces)>16:
            self.faces.popitem(last=False)
        return result

    def raw_identity(self, frame: np.ndarray, face: Face) -> np.ndarray:
        crop,_ = align(frame, face, 112, RECOGNITION_POINTS)
        inp = tensor(crop,(.5,.5,.5),(.5019608,.5019608,.5019608))
        return np.asarray(self.recognizer.run(None,{self.recognizer.get_inputs()[0].name:inp})[0],dtype=np.float32).reshape(1,-1)

    def identity(self, frame: np.ndarray, face: Face) -> np.ndarray:
        key=image_digest(frame),face.id
        if key in self.embeddings:
            self.embeddings.move_to_end(key)
            return self.embeddings[key]
        raw=self.raw_identity(frame,face)
        found=np.asarray(self.converter.run(None,{self.converter.get_inputs()[0].name:raw})[0],dtype=np.float32).reshape(1,-1)
        if self.normalize_id:
            found=unit(found)
        elif not np.isfinite(found).all():
            raise ValueError("Invalid converted identity")
        self.embeddings[key]=found
        while len(self.embeddings)>32:
            self.embeddings.popitem(last=False)
        return found

    def swap(self, frame: np.ndarray, target: Face, source_encoding: np.ndarray, restoration: float = 0., feather: float = .12, blend: float = 1., color_correction: bool = False) -> tuple[np.ndarray,np.ndarray]:
        validate_frame(frame)
        if not 0 <= restoration <= 1 or not 0 <= blend <= 1 or not .03 <= feather <= .35:
            raise ValueError("Invalid processing settings")
        crop,matrix=align(frame,target,256,SWAP_POINTS)
        image_tensor=tensor(crop,self.mean,self.std)
        inputs = {}
        for node in self.swapper.get_inputs():
            if len(node.shape)==4:
                inputs[node.name]=image_tensor
            elif len(node.shape)==2:
                inputs[node.name]=np.asarray(source_encoding,dtype=np.float32)
            else:
                raise RuntimeError("Unexpected ONNX model signature")
        if len(inputs)!=2:
            raise RuntimeError("Unexpected ONNX inputs")
        result=np.asarray(self.swapper.run(None,inputs)[0],dtype=np.float32).squeeze(0)
        if result.shape!=(3,256,256) or not np.isfinite(result).all():
            raise RuntimeError("Invalid result from swapper")
        output=result.transpose(1,2,0)
        if self.bundle=="ghost":
            output=output*.5+.5
        bgr=np.rint(output[:,:,::-1].clip(0,1)*255).astype(np.uint8)
        mask=self.mask if feather==.12 else soft_face_mask(256,feather)
        if color_correction:
            covered=mask>.8
            before=crop[covered].astype(np.float32);after=bgr[covered].astype(np.float32)
            adjusted=(bgr.astype(np.float32)-after.mean(axis=0))*(before.std(axis=0)/np.maximum(after.std(axis=0),1)).clip(.65,1.5)+before.mean(axis=0)
            bgr=np.rint(.55*bgr+.45*adjusted).clip(0,255).astype(np.uint8)
        if restoration:
            if self.restorer is None:
                self.restorer = session(self.models / "gfpgan_1.4.onnx", "cpu")
            up = cv2.resize(bgr, (512, 512), interpolation=cv2.INTER_CUBIC)
            restored = np.asarray(self.restorer.run(None, {self.restorer.get_inputs()[0].name:
                tensor(up, (.5,.5,.5), (.5,.5,.5))})[0], dtype=np.float32)
            if restored.shape != (1,3,512,512) or not np.isfinite(restored).all():
                raise RuntimeError("Invalid restoration output")
            restored = np.rint((restored[0].transpose(1,2,0)[:,:,::-1]*.5+.5).clip(0,1)*255).astype(np.uint8)
            bgr = cv2.addWeighted(up, 1-restoration, restored, restoration, 0)
            return composite(frame, bgr, matrix*2, soft_face_mask(512,feather)*blend)
        return composite(frame,bgr,matrix,mask*blend)
