"""Resumable local stage-0 model download; do not use arbitrary URLs."""
from __future__ import annotations
import concurrent.futures
import hashlib
import json
from pathlib import Path
import subprocess
import zlib

ROOT=Path(__file__).resolve().parents[1]
CACHE=ROOT/".local"
MODELS=CACHE/"models"
ASSETS={
 "arcface_w600k_r50.onnx":("models-3.0.0",174388474,None),
 "simswap_256.onnx":("models-3.0.0",220368724,None),
 "ghost_1_256.onnx":("models-3.0.0",514902950,None),
 "crossface_ghost.onnx":("models-3.4.0",22083800,"9ec5862d9ff1f723a7380ea89baf87cddec9c56670d4db766702657939284957"),
 "crossface_simswap.onnx":("models-3.4.0",22083800,"6452a261ec30cc30afdbe4a426d82c3b10a476f2df794e3494071c02574e6829"),
 "yunet_2023_mar.onnx":("models-3.4.0",232475,"490d79bc15c0e958d91c999c566c6a338b310ead96e0274dd004e59dd6abecb9"),
}
def verify(path, expected, known_sha, url):
    if path.stat().st_size != expected:
        raise RuntimeError(f"Incorrect size for {path.name}")
    digest=hashlib.sha256();crc=0
    with path.open("rb") as f:
        for chunk in iter(lambda:f.read(1024*1024),b""):
            digest.update(chunk);crc=zlib.crc32(chunk,crc)
    sha=digest.hexdigest()
    if known_sha and sha!=known_sha:
        raise RuntimeError(f"Publisher SHA-256 mismatch: {path.name}")
    checksum=subprocess.check_output(["curl","-fLsS","--retry","2","--max-time","60",url.replace(".onnx",".hash")],text=True).strip().lower()
    if len(checksum)!=8 or checksum!=f"{crc:08x}":
        raise RuntimeError(f"Publisher CRC32 mismatch: {path.name}")
    return sha,checksum
def fetch(item):
    name,(tag,size,known_sha)=item
    url=f"https://github.com/facefusion/facefusion-assets/releases/download/{tag}/{name}"
    path=MODELS/name; temp=path.with_suffix(".part")
    if not path.exists():
        if not temp.exists() or temp.stat().st_size<size:
            subprocess.run(["curl","-fLsS","--retry","5","--retry-delay","4","--connect-timeout","30",
                            "--speed-limit","1024","--speed-time","180","-C","-","-o",str(temp),url],check=True)
        sha,checksum=verify(temp,size,known_sha,url)
        temp.replace(path)
    else:
        sha,checksum=verify(path,size,known_sha,url)
    print(f"{name}: verified {size} bytes, SHA-256 {sha}",flush=True)
    return {"id":name,"filename":name,"url":url,"bytes":size,"sha256":sha,
            "publisher_digest":f"sha256:{known_sha}" if known_sha else None,"publisher_checksum":checksum}
if __name__=="__main__":
    MODELS.mkdir(parents=True,exist_ok=True)
    with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:
        rows=list(pool.map(fetch,ASSETS.items()))
    (CACHE/"model-lock.json").write_text(json.dumps(rows,indent=2)+"\n")
