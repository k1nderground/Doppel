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
