"""Generate the small raw-verification fixture bundle used by contract tests."""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts/contracts'))
from generator import generate_bundle


def generate():
    return generate_bundle(
        ROOT / 'schemas/common/tests/raw-fixture.fbs',
        ROOT / 'crates/tools-frontend-contracts/tests/generated',
        ROOT / 'packages/contracts/src/raw-fixtures',
        ROOT / 'packages/contracts/python/raw_fixture',
        ROOT / 'schemas/common/tests/generated',
        payload_namespaces=('App.Fixture.V1',),
    )


if __name__ == '__main__':
    result = generate()
    print(f"Generated {len(result['objects'])} fixture tables and {len(result['payload_catalog'])} payload registrations")
