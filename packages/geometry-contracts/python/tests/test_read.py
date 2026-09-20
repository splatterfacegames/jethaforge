"""Bounded geometry readers replay the committed Rust-written fixtures."""
import json
import math
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / 'packages' / 'contracts' / 'python'))
sys.path.insert(0, str(ROOT / 'packages' / 'geometry-contracts' / 'python'))

import tools_frontend_geometry_contracts as geometry

FIXTURES = ROOT / 'schemas' / 'geometry' / 'tests' / 'fixtures'


def fixture(name):
    return (FIXTURES / name).read_bytes()


class ReadTests(unittest.TestCase):
    def test_manifest_lists_every_fixture(self):
        manifest = json.loads((FIXTURES / 'manifest.json').read_text())
        for name, entry in manifest.items():
            self.assertEqual((FIXTURES / entry['file']).stat().st_size, entry['bytes'])
            self.assertTrue(entry['root'].endswith('Artifact'))

    def test_mesh_fixture_bit_exact(self):
        artifact = geometry.read_mesh_artifact(fixture('mesh.bin'))
        data = artifact.Data()
        self.assertEqual(data.VertexIdsLength(), 3)
        self.assertEqual(data.VertexIds(0), 0)
        self.assertEqual(data.VertexIds(1), (1 << 53) + 1)
        self.assertEqual(data.VertexIds(2), (1 << 64) - 1)
        self.assertTrue(math.copysign(1.0, data.Positions(0)) < 0)  # -0 preserved
        self.assertEqual(data.Positions(1), 1.0)
        self.assertEqual(data.FaceIds(0), 42)

    def test_other_roots(self):
        topology = geometry.read_topology_artifact(fixture('topology.bin'))
        self.assertEqual(topology.Data().FaceIds(0), 42)
        self.assertEqual(topology.Data().TrianglesLength(), 3)
        rig = geometry.read_rig_artifact(fixture('rig.bin'))
        self.assertEqual(rig.Data().JointsLength(), 2)
        self.assertEqual(rig.Data().Joints(0).Id(), b'child')
        self.assertEqual(rig.Data().Joints(0).Parent().Value(), 1)
        self.assertEqual(rig.Data().InverseBindLength(), 32)
        skin = geometry.read_skin_artifact(fixture('skin.bin'))
        data = skin.Data()
        self.assertEqual([data.VertexOffsets(i) for i in range(4)], [0, 2, 2, 3])
        self.assertEqual(data.JointIndices(0), 5)
        self.assertTrue(math.copysign(1.0, data.Weights(0)) < 0)
        pose = geometry.read_pose_artifact(fixture('pose.bin'))
        self.assertEqual(pose.Data().LocalLength(), 32)
        self.assertEqual(pose.Data().Local(14), -2.5)
        self.assertTrue(math.copysign(1.0, pose.Data().MorphWeights(1)) < 0)

    def test_rejects_oversize_corrupt_and_noncontiguous(self):
        good = fixture('mesh.bin')
        with self.assertRaises(Exception):
            geometry.read_mesh_artifact(good, {'max_bytes': 8})
        corrupt = bytearray(good)
        corrupt[4] = 0x58
        with self.assertRaises(Exception):
            geometry.read_mesh_artifact(corrupt)
        with self.assertRaises(Exception):
            geometry.read_mesh_artifact(
                memoryview(good)[::1][: len(good) - 4])
        spent = {'tables': 2**63, 'apparent_bytes': 0}
        with self.assertRaises(Exception):
            geometry.read_mesh_artifact(good, budget=spent)


if __name__ == '__main__':
    unittest.main()
