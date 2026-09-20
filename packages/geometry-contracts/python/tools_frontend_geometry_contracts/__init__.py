"""Bounded geometry artifact readers over the shared raw verifier."""
import json
from pathlib import Path

from tools_frontend_contracts import Codec
from tools_frontend_contracts.raw import normalize_limits, owned_bytes
from .generated.App.Geometry.V1 import (MeshArtifact, PoseArtifact, RigArtifact,
                                      SkinArtifact, TopologyArtifact)

METADATA = json.loads((Path(__file__).parent / 'generated' / 'metadata.json').read_text())


def _codec():
    return Codec(METADATA)


def _read(root, accessor, data, limits, budget):
    bytes_ = owned_bytes(data, normalize_limits(limits)['max_bytes'])
    _codec().verify_root_with_budget(
        root, bytes_, limits or {},
        budget if budget is not None else {'tables': 0, 'apparent_bytes': 0}, 0)
    return accessor(bytes_)


def read_mesh_artifact(data, limits=None, budget=None):
    return _read('MeshArtifact', MeshArtifact.MeshArtifact.GetRootAsMeshArtifact,
                 data, limits, budget)


def read_topology_artifact(data, limits=None, budget=None):
    return _read('TopologyArtifact', TopologyArtifact.TopologyArtifact.GetRootAsTopologyArtifact,
                 data, limits, budget)


def read_rig_artifact(data, limits=None, budget=None):
    return _read('RigArtifact', RigArtifact.RigArtifact.GetRootAsRigArtifact,
                 data, limits, budget)


def read_skin_artifact(data, limits=None, budget=None):
    return _read('SkinArtifact', SkinArtifact.SkinArtifact.GetRootAsSkinArtifact,
                 data, limits, budget)


def read_pose_artifact(data, limits=None, budget=None):
    return _read('PoseArtifact', PoseArtifact.PoseArtifact.GetRootAsPoseArtifact,
                 data, limits, budget)
