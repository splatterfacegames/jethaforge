"""Fresh three-language runtime portability and reproducibility gate; no shared fixture cache."""
import hashlib
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).parent / 'tests'))
from fixtures import fixtures, runtime_codec
from adversarial import generate as generate_adversarial


def run(*args, env=None):
    subprocess.run(args, cwd=ROOT, env=env, check=True)


def generated_hashes():
    directories = ['schemas/runtime/generated', 'schemas/runtime/tests/generated', 'crates/tools-frontend-runtime-contracts/src/generated', 'crates/tools-frontend-runtime-contracts/tests/generated', 'packages/runtime-contracts/src/generated', 'packages/runtime-contracts/src/retained-fixtures', 'packages/workers/python/tools_frontend_worker/generated']
    return {str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest()
            for d in directories for p in (ROOT / d).rglob('*')
            if p.is_file() and '__pycache__' not in p.parts and p.suffix in ('.rs', '.ts', '.py', '.json', '.bfbs')}


def main():
    before = generated_hashes()
    run(sys.executable, 'schemas/runtime/generate.py')
    if before != generated_hashes():
        raise RuntimeError('Runtime generated resources were stale')
    with tempfile.TemporaryDirectory(prefix='runtime-conformance-') as name:
        directory = Path(name); fixture_path = directory / 'fixtures.json'
        values = fixtures(); fixture_path.write_text(json.dumps(values))
        assert set(values) == {r['root'] for r in runtime_codec.catalog()}, 'Every public registration requires a portability fixture'
        generate_adversarial(directory / 'invalid')
        environment = os.environ | {'RUNTIME_MATRIX_DIR': name, 'RUNTIME_FIXTURES_PATH': str(fixture_path), 'RUNTIME_INVALID_DIR': str(directory / 'invalid')}
        run(sys.executable, 'schemas/runtime/tests/test_contracts.py', env=environment)
        run('cargo', 'test', '-p', 'tools-frontend-runtime-contracts', env=environment)
        (directory / 'python').mkdir()
        for root, value in values.items():
            (directory / 'python' / (root + '.bin')).write_bytes(runtime_codec.encode(root, value))
        run('cargo', 'run', '-q', '-p', 'tools-frontend-runtime-contracts', '--example', 'runtime_conformance', '--', 'emit', str(fixture_path), str(directory / 'rust'))
        run('npx.cmd' if os.name == 'nt' else 'npx', 'vitest', 'run', 'packages/runtime-contracts/src/runtime.test.ts', env=environment)
        for language in ('rust', 'typescript'):
            for root, value in values.items():
                expected = runtime_codec.decode(root, runtime_codec.encode(root, value))
                assert runtime_codec.decode(root, (directory / language / (root + '.bin')).read_bytes()) == expected
        for language in ('python', 'typescript'):
            run('cargo', 'run', '-q', '-p', 'tools-frontend-runtime-contracts', '--example', 'runtime_conformance', '--', 'verify', str(fixture_path), str(directory / language))
        print(f'Fresh runtime matrix: {len(values)} roots × 3 encoders × 3 decoders passed')


if __name__ == '__main__':
    main()
