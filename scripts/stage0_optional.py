"""Measure optional restoration separately; demonstrate actual CoreML nodes."""
from collections import Counter
import json
from pathlib import Path
import time
import cv2
import numpy as np
import psutil
from engine.vision import Engine, read_image
from engine.model_paths import development_model_dir
from scripts.stage0_benchmark import portrait_canvas, stats

out=Path('reports/stage0/optional');out.mkdir(parents=True,exist_ok=True)
e=Engine(development_model_dir(Path.cwd()),'ghost','coreml',out/'coreml-profile')
frame=portrait_canvas(read_image(Path('.local/fixtures/man2.jpg')),1920,1080)
stock=read_image(Path('.local/fixtures/john.png'))
face,=e.detect(frame); source,=e.detect(stock)
encoding=e.identity(stock,source)
base,mask=e.swap(frame,face,encoding)
profile_file=e.swapper.end_profiling()
profile=json.loads(Path(profile_file).read_text())
counts=Counter(row.get('args',{}).get('provider') for row in profile if row.get('args',{}).get('provider'))
assert counts['CoreMLExecutionProvider']>0,counts
profile_file=Path(profile_file)
# End profiling before timed operations. Load restoration lazily.
def restoration():
    start=time.perf_counter(); result, m=e.swap(frame,face,encoding,restoration=.7)
    ok,encoded=cv2.imencode('.png',result,[cv2.IMWRITE_PNG_COMPRESSION,1]); assert ok
    assert np.array_equal(result[m==0],frame[m==0]);assert result.shape==frame.shape
    return (time.perf_counter()-start)*1000,result
cold,_=restoration()
for _ in range(3): restoration()
values=[]
for _ in range(20):
    ms,r=restoration();values.append(ms)
assert np.any(r!=base)
cv2.imwrite(str(out/'before-restoration.png'),base);cv2.imwrite(str(out/'after-restoration.png'),r)
result={'coreml_profile_node_events':dict(counts),'gfpgan_cpu_cold_ms':round(cold,2),'gfpgan_cpu_warm_full':stats(values),'rss_bytes':psutil.Process().memory_info().rss,'full_dimensions':[1920,1080],'unchanged_outside_mask':True}
(out/'metrics.json').write_text(json.dumps(result,indent=2)+'\n');print(result,flush=True)
