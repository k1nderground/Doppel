"""Development/benchmark discovery; packaged runtime always receives its explicit model path."""
import os
from pathlib import Path

def development_model_dir(root:Path)->Path:
    if explicit:=os.environ.get('DOPPEL_MODELS_DIR'):return Path(explicit).expanduser().resolve()
    local=root/'.local/models'
    shared=Path.home()/'Library/Application Support/com.k1nderground.doppel/models'
    if not (local/'ghost_1_256.onnx').exists() and (shared/'ghost_1_256.onnx').exists():return shared
    return local
