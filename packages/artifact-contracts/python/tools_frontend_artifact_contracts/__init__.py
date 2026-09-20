"""Bounded artifact payload-reference reader over the shared raw verifier."""
import json
import sys
from pathlib import Path

from tools_frontend_contracts import Codec
from tools_frontend_contracts.raw import normalize_limits, owned_bytes

# The foreign runtime bindings self-import the unprefixed namespace; the owning
# generated tree is the only `ToolsFrontend` package this module claims.
import tools_frontend_worker
_worker_generated = Path(tools_frontend_worker.__file__).parent / 'generated'
if str(_worker_generated) not in sys.path:
    sys.path.append(str(_worker_generated))

from .generated.ToolsFrontend.Artifacts.V1 import ArtifactPayloadReference

METADATA = json.loads((Path(__file__).parent / 'generated' / 'metadata.json').read_text())


def read_artifact_payload_reference(data, limits=None, budget=None):
    bytes_ = owned_bytes(data, normalize_limits(limits)['max_bytes'])
    Codec(METADATA).verify_root_with_budget(
        'ArtifactPayloadReference', bytes_, limits or {},
        budget if budget is not None else {'tables': 0, 'apparent_bytes': 0}, 0)
    return ArtifactPayloadReference.ArtifactPayloadReference.GetRootAsArtifactPayloadReference(bytes_)
