"""Generate the geometry contract bundle (mesh/rig/skin/pose payload roots)."""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts/contracts'))
from generator import generate_bundle


def generate():
    return generate_bundle(
        ROOT / 'schemas/geometry/geometry.fbs',
        ROOT / 'crates/tools-frontend-geometry-contracts/src/generated',
        ROOT / 'packages/geometry-contracts/src/generated',
        ROOT / 'packages/geometry-contracts/python/tools_frontend_geometry_contracts/generated',
        ROOT / 'schemas/geometry/generated',
        payload_namespaces=('App.Geometry.V1',),
        python_self_prefix='tools_frontend_geometry_contracts.generated',
    )


if __name__ == '__main__':
    result = generate()
    print(f"Generated {len(result['objects'])} geometry tables.")
