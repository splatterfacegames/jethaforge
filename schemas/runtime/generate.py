"""Generate runtime accessors, independent BFBS catalogs and the union codec metadata."""
import json
import os
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts/contracts'))
from generator import generate_bundle, generate_rust


def generate():
    cache = Path(os.environ.get('TOOLS_FRONTEND_CONTRACTS_CACHE', str(ROOT / '.tools')))
    cache.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='runtime-generation-', dir=cache) as directory:
        return generate_staged(Path(directory))


def generate_staged(stage):
    schema = ROOT / 'schemas/runtime'
    rust = stage / 'rust'
    ts = stage / 'ts'
    python = stage / 'python'
    descriptors = stage / 'descriptors'
    combined = None
    identifiers = {}
    registrations = {}
    for group in ('artifacts', 'jobs', 'worker'):
        target = descriptors / group
        metadata = generate_bundle(schema / (group + '.fbs'), rust, ts, python, target, includes=(schema,))
        identifiers.update(metadata['identifiers'])
        catalog = []
        for name, table in metadata['objects'].items():
            attrs = table['attributes']
            if attrs.get('runtime_catalog') != 'tools.' + group + '/v1':
                continue
            item = {'catalog_revision': attrs['runtime_catalog'], 'kind': attrs['runtime_kind'],
                    'root': name, 'descriptor_sha256': metadata['descriptor_sha256'],
                    'correlation': attrs.get('correlation'), 'input_type': table['namespace'] + '.' + name}
            registrations[name] = item
            catalog.append(item)
        (target / 'runtime-catalog.json').write_text(json.dumps(catalog, indent=2, sort_keys=True) + '\n')
        combined = metadata
    combined['identifiers'].update(identifiers)
    combined['runtime_catalog'] = registrations
    data = json.dumps(combined, indent=2, sort_keys=True) + '\n'
    (descriptors / 'projection.json').write_text(data)
    (descriptors / 'catalog.json').write_text(json.dumps(list(registrations.values()), indent=2, sort_keys=True) + '\n')
    (ts / 'metadata.ts').write_text('// Generated from BFBS; do not edit.\nexport const metadata = ' + data.rstrip() + ' as const;\n')
    (python / 'metadata.json').write_text(data)
    generate_rust(combined, rust)
    projection = rust / 'projection_generated.rs'
    projection.write_text(projection.read_text().replace('max_depth:64', 'max_depth:32'))
    # flatc emits glob imports of the file module for same-namespace includes;
    # point these generated imports at the included namespace's actual symbols.
    for generated in rust.glob('*_generated.rs'):
        content = generated.read_text()
        for group in ('artifacts', 'jobs'):
            content = content.replace('use crate::' + group + '_generated::*;', 'use crate::' + group + '_generated::tools_frontend::runtime::v1::*;')
        generated.write_text(content)
    # Publish only the final combined bundle. Intermediate include metadata must
    # never replace the usable union codec while another workspace task builds.
    destinations = ((rust, ROOT / 'crates/tools-frontend-runtime-contracts/src/generated'),
                    (ts, ROOT / 'packages/runtime-contracts/src/generated'),
                    (python, ROOT / 'packages/workers/python/tools_frontend_worker/generated'),
                    (descriptors, schema / 'generated'))
    for source, destination in destinations:
        for path in source.rglob('*'):
            if not path.is_file():
                continue
            target = destination / path.relative_to(source)
            data = path.read_bytes()
            if target.exists() and target.read_bytes() == data:
                continue
            target.parent.mkdir(parents=True, exist_ok=True)
            with tempfile.NamedTemporaryFile(dir=target.parent, delete=False) as output:
                output.write(data)
                temporary = output.name
            os.replace(temporary, target)
    for version in ('v1', 'v2'):
        retained_rust = ROOT / 'crates/tools-frontend-runtime-contracts/tests/generated' / version
        generate_bundle(schema / 'tests' / ('retained-' + version) / 'retained.fbs',
                        retained_rust,
                        ROOT / 'packages/runtime-contracts/src/retained-fixtures' / version,
                        schema / 'tests/generated/python',
                        schema / 'tests/generated' / version)
        adapter = retained_rust / 'projection_generated.rs'
        adapter.write_text(adapter.read_text().replace('use crate::*;', 'use super::*;'))
    return combined


if __name__ == '__main__':
    print('Generated', len(generate()['runtime_catalog']), 'runtime registrations')
