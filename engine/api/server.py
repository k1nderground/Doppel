"""Bounded JSON-lines subprocess protocol. No network listener, no shell actions."""
from __future__ import annotations
import argparse
import json
import platform
import sys
from pathlib import Path
# Packaged application resources are signed and must remain immutable.
sys.dont_write_bytecode = True
import onnxruntime as ort
# -I mode ignores CWD and PYTHONPATH. Import only the application-owned package.
ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT))
from engine.catalog import Catalog
from engine.workspace import Workspace
from engine.jobs import process_job, Cancelled

MAX_LINE = 64 * 1024
PROTOCOL = 1

def emit(payload: dict) -> None:
    print(json.dumps(payload, separators=(',', ':'), allow_nan=False), flush=True)

def handle(method: str, params: dict, catalog:Catalog, workspace:Workspace, ident:int) -> dict:
    if method == 'ping':return {'pong': True}
    if method == 'status':
        if catalog.selected and catalog.engine is None:
            try:catalog.select(catalog.selected)
            except RuntimeError:pass
        return {'ready': True, 'python': platform.python_version(),
                'providers': [p for p in ort.get_available_providers() if p in ('CPUExecutionProvider','CoreMLExecutionProvider')],
                'protocol': PROTOCOL, 'error': None}
    if method=='process_job':return process_job(workspace,catalog,params,lambda progress:emit({'event':'job','id':ident,'progress':progress}))
    if method=='detect_faces':
        if catalog.engine is None:
            if catalog.selected is None:raise RuntimeError('MODEL_NOT_READY')
            catalog.select(catalog.selected)
        return workspace.detect(catalog.engine,params['imageId'],params['revision'],params.get('roi'))
    if method=='export_result':return workspace.export(params['imageId'],Path(params['destination']))
    if method=='prune_session':return workspace.prune(params['keep'])
    if method=='open_image':return workspace.open(Path(params['path']))
    if method=='thumbnail':return workspace.thumbnail(Path(params['path']),params['size'])
    if method=='list_bundles':return catalog.listing()
    if method in ('install_bundle','select_bundle','remove_bundle'):
        bundle=params.get('bundle')
        if bundle not in catalog.bundles:raise ValueError('UNKNOWN_BUNDLE')
        if method=='install_bundle':return catalog.install(bundle,params.get('restoration') is True, lambda progress:emit({'event':'download','id':ident,'progress':progress}))
        if method=='select_bundle':
            changed=catalog.selected!=bundle;result=catalog.select(bundle)
            if changed:workspace.reset_faces()
            return result
        active=catalog.selected==bundle;result=catalog.remove(bundle)
        if active:workspace.reset_faces()
        return result
    raise ValueError('INVALID_REQUEST')

def main() -> None:
    parser=argparse.ArgumentParser();parser.add_argument('--manifest',type=Path,default=ROOT/'manifests/models.json');parser.add_argument('--models',type=Path,default=ROOT/'.local/models');parser.add_argument('--state',type=Path,default=ROOT/'.local/catalog.json');parser.add_argument('--session',type=Path,default=ROOT/'.local/session');args=parser.parse_args()
    catalog=Catalog(args.manifest,args.models,args.state)
    workspace=Workspace(args.session)
    emit({'event': 'ready', 'protocol': PROTOCOL})
    while True:
        line=sys.stdin.buffer.readline(MAX_LINE+1)
        if not line:return
        if len(line)>MAX_LINE or not line.endswith(b'\n'):return
        ident=None
        try:
            request=json.loads(line)
            if not isinstance(request,dict) or not {'id','method'}<=set(request)<={'id','method','params'} or type(request['id']) is not int or request['id']<0 or not isinstance(request['method'],str) or not isinstance(request.get('params',{}),dict):raise ValueError('INVALID_REQUEST')
            ident=request['id'];emit({'id':ident,'result':handle(request['method'],request.get('params',{}),catalog,workspace,ident)})
        except (ValueError,TypeError,KeyError):emit({'id':ident,'error':'INVALID_REQUEST'})
        except Cancelled:emit({'id':ident,'error':'JOB_CANCELLED'})
        except (OSError,RuntimeError) as err:
            code=str(err) if str(err).startswith(('MODEL_','EXPORT_','IMAGE_','RESOURCE_')) and len(str(err))<64 else 'MODEL_OPERATION_FAILED'
            emit({'id':ident,'error':code})
        except Exception:emit({'id':ident,'error':'ENGINE_OPERATION_FAILED'})
if __name__ == '__main__':main()
