"""Generator payload metadata, foreign imports and atomic-refusal regression tests."""
import hashlib, json, subprocess, sys, tempfile, unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.dont_write_bytecode = True
sys.path[:0] = [str(ROOT / 'scripts/contracts')]
from generator import generate_bundle


def tree(root):
    return {p.relative_to(root).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in sorted(root.rglob('*')) if p.is_file()}


class OptOutIdentity(unittest.TestCase):
    """Bundles generated without payload_namespaces stay byte-identical."""

    def test_common_bundle_optout_is_unchanged(self):
        before = tree(ROOT / 'crates/tools-frontend-contracts/src/generated') | \
            tree(ROOT / 'packages/contracts/src/generated') | \
            tree(ROOT / 'packages/contracts/python') | \
            tree(ROOT / 'schemas/generated')
        subprocess.run([sys.executable, str(ROOT / 'scripts/contracts/generate.py')],
                       cwd=ROOT, check=True)
        after = tree(ROOT / 'crates/tools-frontend-contracts/src/generated') | \
            tree(ROOT / 'packages/contracts/src/generated') | \
            tree(ROOT / 'packages/contracts/python') | \
            tree(ROOT / 'schemas/generated')
        self.assertEqual(before, after)


class NegativeGeneration(unittest.TestCase):
    """Malformed schema rejects before any destination file is replaced."""

    def write_schema(self, directory, body):
        schema = directory / 'bad.fbs'
        schema.write_text(body)
        return schema

    def staged(self, directory):
        out = directory / 'out'
        for sub in ('rust', 'ts', 'python', 'descriptors'):
            target = out / sub
            target.mkdir(parents=True)
            (target / 'keep.txt').write_text('previous usable output')
        return out

    def assert_unchanged(self, out):
        for sub in ('rust', 'ts', 'python', 'descriptors'):
            self.assertEqual((out / sub / 'keep.txt').read_text(), 'previous usable output')

    def test_incomplete_payload_attributes_reject(self):
        with tempfile.TemporaryDirectory() as name:
            directory = Path(name)
            schema = self.write_schema(directory, 'namespace App.Bad.V1;\n'
                'attribute "payload_catalog";\nattribute "payload_kind";\nattribute "action_kind";\nattribute "catalog_revision";\n'
                'table P (payload_catalog:"x/v1") { a:double; }\n'
                'table Root { p:P; }\nroot_type Root;\n')
            out = self.staged(directory)
            with self.assertRaises(ValueError):
                generate_bundle(schema, out / 'rust', out / 'ts', out / 'python',
                                out / 'descriptors', payload_namespaces=('App.Bad.V1',))
            self.assert_unchanged(out)

    def test_action_and_payload_collide_reject(self):
        with tempfile.TemporaryDirectory() as name:
            directory = Path(name)
            schema = self.write_schema(directory, 'namespace App.Bad.V1;\n'
                'attribute "payload_catalog";\nattribute "payload_kind";\nattribute "action_kind";\nattribute "catalog_revision";\n'
                'table P (payload_catalog:"x/v1", payload_kind:"x.p/v1",'
                ' action_kind:"x.a/v1", catalog_revision:"x/v1") { a:double; }\n'
                'table Root { p:P; }\nroot_type Root;\n')
            out = self.staged(directory)
            with self.assertRaises(ValueError):
                generate_bundle(schema, out / 'rust', out / 'ts', out / 'python',
                                out / 'descriptors', payload_namespaces=('App.Bad.V1',))
            self.assert_unchanged(out)

    def test_identifier_on_non_payload_root_rejects(self):
        with tempfile.TemporaryDirectory() as name:
            directory = Path(name)
            schema = self.write_schema(directory, 'namespace App.Bad.V1;\n'
                'attribute "payload_catalog";\nattribute "payload_kind";\nattribute "action_kind";\nattribute "catalog_revision";\n'
                'table P (payload_catalog:"x/v1", payload_kind:"x.p/v1") { a:double; }\n'
                'table Root { p:P; }\nroot_type Root;\nfile_identifier "BAD1";\n')
            out = self.staged(directory)
            with self.assertRaises(ValueError):
                generate_bundle(schema, out / 'rust', out / 'ts', out / 'python',
                                out / 'descriptors', payload_namespaces=('App.Bad.V1',))
            self.assert_unchanged(out)


class ExternalBundle(unittest.TestCase):
    """Included namespaces declared external resolve through their published export."""

    def test_dead_namespace_barrel_does_not_fail_resolution(self):
        with tempfile.TemporaryDirectory() as name:
            directory = Path(name)
            include = directory / 'control.fbs'
            include.write_text('namespace App.Control.V1;\ntable K { x:double; }\nroot_type K;\n')
            schema = directory / 'use.fbs'
            schema.write_text('include "control.fbs";\nnamespace Use.V1;\n'
                              'table R { a:double; }\nroot_type R;\n')
            metadata = directory / 'dependency.json'
            metadata.write_text(json.dumps({'identifiers': {'K': 'TFC1'}}))
            out = directory / 'out'
            result = generate_bundle(
                schema, out / 'rust', out / 'ts', out / 'python', out / 'descriptors',
                includes=[directory],
                external_namespaces={'App.Control.V1': {
                    'metadata': str(metadata), 'export': '@external/control'}})
            self.assertIn('R', result['objects'])
            # flatc's namespace barrel re-exports the aliased include under the
            # local stem; it is deleted, not resolved.
            self.assertFalse((out / 'ts/use/v1.ts').exists())
            self.assertTrue((out / 'ts/use/v1/r.ts').exists())
            self.assertEqual(result['identifiers']['K'], 'TFC1')


class ForeignInclude(unittest.TestCase):
    """An external namespace pulled in by include rewrites every reference."""

    def test_include_alias_barrel_resolves_to_published_export(self):
        with tempfile.TemporaryDirectory() as name:
            directory = Path(name)
            schema = directory / 'app.fbs'
            schema.write_text('include "control.fbs";\n'
                'namespace Atelier.V1;\n'
                'table P { r:App.Control.V1.ResourceRef; }\nroot_type P;\n')
            out = directory / 'out'
            generate_bundle(schema, out / 'rust', out / 'ts', out / 'python',
                            out / 'descriptors',
                            includes=[ROOT / 'schemas/common'],
                            external_namespaces={'App.Control.V1': {
                                'metadata': ROOT / 'schemas/generated/projection.json',
                                'export': '@jethac/tools-frontend-stack/contracts'}})
            # The including namespace's flatc barrel carries the include alias
            # ('export * as V1 from "./control/v1.js"') and is deleted with every
            # other namespace barrel; the published export lands in bindings.ts.
            bindings = (out / 'ts/bindings.ts').read_text()
            self.assertIn('export * from "@jethac/tools-frontend-stack/contracts"',
                          bindings)
            for generated in (out / 'ts').rglob('*.ts'):
                self.assertNotIn('./control/v1', generated.read_text())


class ArtifactBundle(unittest.TestCase):
    """The generated artifact-reference bundle binds the frozen runtime descriptor."""

    def test_foreign_table_uses_shared_runtime_binding(self):
        metadata = json.loads((ROOT / 'schemas/artifacts/generated/projection.json').read_text())
        self.assertEqual(metadata['payload_catalog'],
                         {'tools.artifact-payloads/v1|artifact.payload-reference/v1': {
                             'catalog_revision': 'tools.artifact-payloads/v1',
                             'kind': 'artifact.payload-reference/v1',
                             'descriptor_sha256': metadata['descriptor_sha256'],
                             'root': 'ArtifactPayloadReference',
                             'input_type': 'ToolsFrontend.Artifacts.V1.ArtifactPayloadReference'}})
        # Dependency file identifiers merge in; every object keeps its owner.
        self.assertEqual(metadata['identifiers']['ArtifactPayloadReference'], 'TFP1')
        self.assertEqual(metadata['identifiers']['ArtifactDescriptor'], 'TFA1')
        self.assertEqual(metadata['objects']['ArtifactDescriptor']['namespace'],
                         'ToolsFrontend.Runtime.V1')
        ts = (ROOT / 'packages/artifact-contracts/src/generated/tools-frontend/artifacts/v1/'
              'artifact-payload-reference.ts').read_text()
        self.assertIn('from "@jethac/tools-frontend-stack/runtime-contracts"', ts)
        rust = (ROOT / 'crates/tools-frontend-artifact-contracts/src/generated/'
                'payload-reference_generated.rs').read_text()
        self.assertIn('use tools_frontend_runtime_contracts::*;', rust)
        python = (ROOT / 'packages/artifact-contracts/python/tools_frontend_artifact_contracts/generated/ToolsFrontend/Artifacts/V1/'
                  'ArtifactPayloadReference.py').read_text()
        self.assertIn('tools_frontend_worker.generated.ToolsFrontend.Runtime.V1.ArtifactDescriptor',
                      python)

    def test_field_ids_and_payload_records(self):
        fields = json.loads((ROOT / 'schemas/artifacts/generated/field-ids.json').read_text())
        self.assertEqual(fields['ARTIFACT_PAYLOAD_REFERENCE_ARTIFACT'], 0)
        self.assertEqual(fields['ARTIFACT_PAYLOAD_REFERENCE_ROOT'], 4)
        payloads = json.loads((ROOT / 'schemas/artifacts/generated/payloads.json').read_text())
        self.assertEqual([p['root'] for p in payloads], ['ArtifactPayloadReference'])
        fields = json.loads((ROOT / 'schemas/geometry/generated/field-ids.json').read_text())
        self.assertEqual(fields['MESH_DATA_POSITIONS'], 0)
        self.assertEqual(fields['MESH_TOPOLOGY_VERTEX_IDS'], 0)
        payloads = json.loads((ROOT / 'schemas/geometry/generated/payloads.json').read_text())
        self.assertEqual([p['root'] for p in payloads],
                         ['MeshArtifact', 'PoseArtifact', 'RigArtifact',
                          'SkinArtifact', 'TopologyArtifact'])


if __name__ == '__main__':
    unittest.main()
