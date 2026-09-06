"""Read only the immutable common/v1 envelope through its historical normalizer."""
import json
from pathlib import Path
from .v1 import Codec
metadata=json.loads((Path(__file__).with_suffix('.json')).read_text(encoding='utf-8'))
metadata['objects']['DispatchRequest']=metadata['objects']['OperationRequest']
metadata['identifiers']['DispatchRequest']=metadata['identifiers']['OperationRequest']
codec=Codec(metadata)
def inspect(root,data):
    if root not in ('OperationRequest','OperationReceipt'):raise ValueError('PROTOCOL_INCOMPATIBLE: unsupported envelope root')
    value=codec.decode_json('DispatchRequest' if root=='OperationRequest' else root,data)
    if root=='OperationRequest':Codec.envelope(value)
    return value
