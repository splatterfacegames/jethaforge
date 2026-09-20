"""Generate the artifact-payload-reference bundle against the frozen runtime descriptors."""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts/contracts'))
from generator import generate_bundle


def generate():
    return generate_bundle(
        ROOT / 'schemas/artifacts/payload-reference.fbs',
        ROOT / 'crates/tools-frontend-artifact-contracts/src/generated',
        ROOT / 'packages/artifact-contracts/src/generated',
        ROOT / 'packages/artifact-contracts/python/tools_frontend_artifact_contracts/generated',
        ROOT / 'schemas/artifacts/generated',
        includes=(ROOT / 'schemas',),
        external_namespaces={
            'ToolsFrontend.Runtime.V1': {
                'export': '@jethac/tools-frontend-stack/runtime-contracts',
                'rust': 'tools_frontend_runtime_contracts',
                'python': 'tools_frontend_worker.generated',
                'metadata': str(ROOT / 'schemas/runtime/generated/projection.json'),
            },
        },
        payload_namespaces=('ToolsFrontend.Artifacts.V1',),
        python_self_prefix='tools_frontend_artifact_contracts.generated',
    )


if __name__ == '__main__':
    result = generate()
    print(f"Generated {len(result['objects'])} artifact tables.")
