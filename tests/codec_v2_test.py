"""Frozen Python policy must not resolve a mutable current Codec implementation."""
import hashlib,json,sys,unittest
from pathlib import Path
from unittest.mock import patch
ROOT=Path(__file__).resolve().parents[1]
sys.dont_write_bytecode=True
sys.path[:0]=[str(ROOT/'.tools/python-contracts'),str(ROOT/'packages/contracts/python')]
from tools_frontend_contracts import Codec as CurrentCodec
from tools_frontend_contracts.releases.v2 import Codec

class FrozenCodecTests(unittest.TestCase):
 def test_inventory(self):
  manifest=json.loads((ROOT/'schemas/releases/codec-v2/manifest.json').read_text())
  actual={p.relative_to(ROOT).as_posix() for name in manifest['roots'] for p in ((ROOT/name).rglob('*') if name.endswith('/') else [ROOT/name]) if p.is_file() and '__pycache__' not in p.parts}
  self.assertEqual(actual,set(manifest['files']))
  for path,digest in manifest['files'].items():self.assertEqual(hashlib.sha256((ROOT/path).read_bytes()).hexdigest(),digest,path)
 def test_current_codec_is_never_called(self):
  metadata=json.loads((ROOT/'schemas/generated/projection.json').read_text())
  codec=Codec(metadata);value={'schema':'frame/v1','source_revision':'r','mesh_revision':'m','producer':'frozen-test','sequence':'18446744073709551615','positions':[0,1,2]}
  expected=CurrentCodec(metadata).decode_json('Frame',codec.encode_json('Frame',value))
  with patch.object(CurrentCodec,'encode_json',side_effect=AssertionError('mutable encoder used')),patch.object(CurrentCodec,'decode_json',side_effect=AssertionError('mutable decoder used')):
   self.assertEqual(codec.decode_json('Frame',codec.encode_json('Frame',value)),expected)
  with self.assertRaises(ValueError):Codec(metadata,max_depth=65)
  with self.assertRaises(ValueError):codec.encode_json('Frame',{**value,'positions':[float('nan')]})
 def test_invalid_caller_depth_and_budget_are_rejected_before_traversal(self):
  metadata=json.loads((ROOT/'schemas/generated/projection.json').read_text())
  value={'schema':'frame/v1','source_revision':'r','mesh_revision':'m','producer':'frozen-test','positions':[]}
  for factory in [Codec,CurrentCodec]:
   codec=factory(metadata,max_depth=1);data=codec.encode_json('Frame',value)
   for depth in [-1,float('nan'),float('inf'),.5,1,True]:
    with self.assertRaises(ValueError):codec.decode_json('Frame',data,initial_depth=depth)
   for field,maximum in [('tables',100000),('apparent_bytes',67108864)]:
    for count in [-1,float('nan'),float('inf'),.5,maximum+1,True]:
     budget={'tables':0,'apparent_bytes':0,field:count}
     with self.assertRaises(ValueError):codec.decode_json('Frame',data,budget=budget)
     if not isinstance(count,float) or count==count:self.assertEqual(budget[field],count)
   budget={'tables':0,'apparent_bytes':0};self.assertEqual(codec.decode_json('Frame',data,budget=budget)['positions'],[]);self.assertEqual(budget['tables'],1);self.assertGreater(budget['apparent_bytes'],0)
if __name__=='__main__':unittest.main()
