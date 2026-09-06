import { expect, it } from 'vitest';
import { Raycaster, Vector3 } from 'three';
import { triangulatePath } from './triangulatePath';
import { MeshScene, validateMesh } from './scene3d';
import type { MeshDescriptor, PathDescriptor } from './types';

const ring = (coordinates: number[][]) => coordinates.map(([x, y]) => ({ x, y }));
const square: PathDescriptor = { entityId: 'panel', revision: 17, closed: true, points: ring([[0, 0], [10, 0], [10, 10], [0, 10]]) };
function triangleArea(mesh: MeshDescriptor): number {
  let area = 0;
  for (let i = 0; i < mesh.indices!.length; i += 3) {
    const [a, b, c] = Array.from(mesh.indices!.slice(i, i + 3), value => value * 3);
    const cross = (mesh.positions[b] - mesh.positions[a]) * (mesh.positions[c + 1] - mesh.positions[a + 1]) - (mesh.positions[b + 1] - mesh.positions[a + 1]) * (mesh.positions[c] - mesh.positions[a]);
    expect(cross).toBeGreaterThan(0);
    area += cross / 2;
  }
  return area;
}

it('triangulates a concave outline without filling its missing corner', () => {
  const mesh = triangulatePath({ ...square, points: ring([[0, 0], [4, 0], [4, 1], [1, 1], [1, 4], [0, 4]]) });
  expect(triangleArea(mesh)).toBe(7);
  expect(mesh).toMatchObject({ entityId: 'panel', revision: 17 });
  expect(() => validateMesh(mesh)).not.toThrow();
  const scene = new MeshScene(); scene.update([mesh]);
  expect(scene.pick(new Raycaster(new Vector3(2, 2, 5), new Vector3(0, 0, -1)))).toBeNull();
  expect(scene.pick(new Raycaster(new Vector3(0.5, 2, 5), new Vector3(0, 0, -1)))).toMatchObject({ entityId: 'panel', revision: 17 });
  scene.dispose();
});

it('preserves a hole, exact reference and input coordinates for either winding', () => {
  for (const reverse of [false, true]) {
    const points = reverse ? [...square.points].reverse() : square.points;
    const hole = ring([[3, 3], [7, 3], [7, 7], [3, 7]]);
    const path = { ...square, points: [...points, points[0]], holes: [[...hole, hole[0]]], fill: '#abc123', visible: false };
    const before = JSON.stringify(path);
    const mesh = triangulatePath(path);
    expect(triangleArea(mesh)).toBe(84);
    expect(mesh.positions.length).toBe(24);
    expect(Array.from(mesh.positions.slice(12))).toEqual([3, 3, 0, 7, 3, 0, 7, 7, 0, 3, 7, 0]);
    expect(mesh).toMatchObject({ color: '#abc123', visible: false, entityId: 'panel', revision: 17 });
    expect(JSON.stringify(path)).toBe(before);
    const scene = new MeshScene(); scene.update([{ ...mesh, visible: true }]);
    for (const x of [3.1, 4, 5, 6, 6.9]) for (const y of [3.1, 4, 5, 6, 6.9]) {
      expect(scene.pick(new Raycaster(new Vector3(x, y, 5), new Vector3(0, 0, -1)))).toBeNull();
    }
    expect(scene.pick(new Raycaster(new Vector3(1, 5, 5), new Vector3(0, 0, -1)))).toMatchObject({ entityId: 'panel', revision: 17 });
    scene.dispose();
  }
});

it('rejects open, nonfinite, degenerate, crossing, and invalid hole topology', () => {
  const badPaths: PathDescriptor[] = [
    { ...square, closed: false },
    { ...square, points: ring([[0, 0], [1, 0], [NaN, 1]]) },
    { ...square, points: ring([[0, 0], [1, 0], [2, 0]]) },
    { ...square, points: ring([[0, 0], [1, 0]]) },
    { ...square, points: ring([[0, 0], [10, 10], [0, 10], [10, 0]]) },
    { ...square, holes: [ring([[20, 20], [21, 20], [21, 21]])] },
    { ...square, holes: [ring([[0, 1], [2, 1], [2, 2]])] },
    { ...square, holes: [ring([[2, 2], [8, 2], [8, 8], [2, 8]]), ring([[3, 3], [4, 3], [4, 4]])] },
    { ...square, points: ring([[1e40, 0], [0, 1], [1, 0]]) },
    { ...square, points: ring([[1e10, 0], [1e10 + 1, 0], [1e10 + 1, 1]]) },
    { ...square, points: ring([[1e10, 0], [1e10 + 2048, 0], [1e10 + 2048, 100], [1e10 + 1, 0]]) },
  ];
  for (const path of badPaths) expect(() => triangulatePath(path)).toThrow();
});
