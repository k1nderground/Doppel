import json
from pathlib import Path
import subprocess
import sys

def test_local_server_protocol():
    script=Path(__file__).parents[1]/'api/server.py'
    with subprocess.Popen([sys.executable,'-I','-u',str(script)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as proc:
        assert json.loads(proc.stdout.readline())=={'event':'ready','protocol':1}
        for request in [{'id':1,'method':'ping'},{'id':2,'method':'status'},{'id':3,'method':'arbitrary_command'}]:
            proc.stdin.write(json.dumps(request)+'\n');proc.stdin.flush();resp=json.loads(proc.stdout.readline());assert resp['id']==request['id']
            if request['id']==1:assert resp['result']=={'pong':True}
            if request['id']==2:assert resp['result']['ready'] and 'CPUExecutionProvider' in resp['result']['providers']
            if request['id']==3:assert resp['error']=='INVALID_REQUEST'
        proc.stdin.close();assert proc.wait(timeout=5)==0


def test_engine_never_writes_inside_packaged_resources(tmp_path):
    import shutil
    root=Path(__file__).resolve().parents[2]
    bundle=tmp_path/'signed-resources'
    shutil.copytree(root/'engine',bundle/'engine',ignore=shutil.ignore_patterns('__pycache__','tests'))
    shutil.copytree(root/'manifests',bundle/'manifests')
    before={str(p.relative_to(bundle)):p.read_bytes() for p in bundle.rglob('*') if p.is_file()}
    result=subprocess.run([sys.executable,'-I','-u',str(bundle/'engine/api/server.py'),
        '--models',str(tmp_path/'models'),'--state',str(tmp_path/'state.json'),'--session',str(tmp_path/'session')],
        input='{"id":1,"method":"ping"}\n',capture_output=True,text=True,timeout=10,check=True)
    assert '"pong":true' in result.stdout
    after={str(p.relative_to(bundle)):p.read_bytes() for p in bundle.rglob('*') if p.is_file()}
    assert after==before
