"""Bounded JSON-lines subprocess protocol. No network listener, no shell actions."""
from __future__ import annotations
import json
import platform
import sys
import onnxruntime as ort

MAX_LINE = 64 * 1024
PROTOCOL = 1

def emit(payload: dict) -> None:
    print(json.dumps(payload, separators=(',', ':'), allow_nan=False), flush=True)

def handle(method: str) -> dict:
    if method == 'ping':
        return {'pong': True}
    if method == 'status':
        return {'ready': True, 'python': platform.python_version(),
                'providers': [p for p in ort.get_available_providers() if p in ('CPUExecutionProvider','CoreMLExecutionProvider')],
                'protocol': PROTOCOL, 'error': None}
    raise ValueError('UNKNOWN_METHOD')

def main() -> None:
    emit({'event': 'ready', 'protocol': PROTOCOL})
    while True:
        line=sys.stdin.buffer.readline(MAX_LINE+1)
        if not line:
            return
        if len(line)>MAX_LINE or not line.endswith(b'\n'):
            return
        ident=None
        try:
            request=json.loads(line)
            if not isinstance(request,dict) or set(request)!={'id','method'} or type(request['id']) is not int or request['id']<0 or not isinstance(request['method'],str):
                raise ValueError('INVALID_REQUEST')
            ident=request['id']
            emit({'id':ident,'result':handle(request['method'])})
        except (ValueError,TypeError,KeyError):
            emit({'id':ident,'error':'INVALID_REQUEST'})
if __name__ == '__main__':
    main()
