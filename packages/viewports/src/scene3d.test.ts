import { describe, expect, it, vi } from 'vitest';
import { InstancedMesh, LinearFilter, LinearMipmapLinearFilter, Matrix4, PerspectiveCamera, Raycaster, RepeatWrapping, Vector2 } from 'three';
import { MeshScene, validateMesh } from './scene3d';

const triangle = () => ({ entityId: 'panel', revision: 7, positions: new Float32Array([-1, -1, 0, 1, -1, 0, 0, 1, 0]) });
describe('3D render input ownership', () => {
  it('accepts an initially empty publication without Three.js errors', () => {
    const errors = vi.spyOn(console, 'error').mockImplementation(() => {});
    const scene = new MeshScene();
    scene.update([]);
    expect(scene.group.children).toHaveLength(0);
    expect(scene.bounds().isEmpty()).toBe(true);
    scene.dispose();
    expect(errors).not.toHaveBeenCalled();
  });
  it('clears populated scenes and releases resources without Three.js errors', () => {
    const errors = vi.spyOn(console, 'error').mockImplementation(() => {});
    const scene = new MeshScene(); scene.update([triangle()]);
    const mesh = scene.group.children[0] as import('three').Mesh;
    const geometryDisposed = vi.fn(); const materialDisposed = vi.fn();
    mesh.geometry.addEventListener('dispose', geometryDisposed);
    (mesh.material as import('three').Material).addEventListener('dispose', materialDisposed);
    scene.update([]);
    expect(scene.group.children).toHaveLength(0);
    expect(scene.bounds().isEmpty()).toBe(true);
    expect(scene.pick(new Raycaster())).toBeNull();
    expect(geometryDisposed).toHaveBeenCalledTimes(1);
    expect(materialDisposed).toHaveBeenCalledTimes(1);
    scene.dispose();
    expect(geometryDisposed).toHaveBeenCalledTimes(1);
    expect(materialDisposed).toHaveBeenCalledTimes(1);
    expect(errors).not.toHaveBeenCalled();
  });
  it('rejects malformed positions, indices, normals, transforms and duplicate IDs', () => {
    expect(() => validateMesh({ ...triangle(), positions: new Float32Array([0, 1]) })).toThrow();
    expect(() => validateMesh({ ...triangle(), positions: new Float32Array([0, 0, NaN]) })).toThrow();
    expect(() => validateMesh({ ...triangle(), indices: new Uint16Array([0, 1, 3]) })).toThrow();
    expect(() => validateMesh({ ...triangle(), normals: new Float32Array([0, 0, 1]) })).toThrow();
    expect(() => validateMesh({ ...triangle(), transform: { scale: [1, Infinity, 1] } })).toThrow();
    expect(() => validateMesh({ ...triangle(), instances: [{ position: [0, 0, NaN] }] })).toThrow();
    const scene = new MeshScene();
    expect(() => scene.update([triangle(), triangle()])).toThrow();
    expect(scene.group.children).toHaveLength(0);
  });
  it('rejects malformed uvs, maps and alphaTest', () => {
    expect(() => validateMesh({ ...triangle(), uvs: new Float32Array([0, 0]) })).toThrow();
    expect(() => validateMesh({ ...triangle(), uvs: new Float32Array([0, 0, 1, NaN, 0.5, 1]) })).toThrow();
    expect(() => validateMesh({ ...triangle(), map: { data: new Uint8Array(4), width: 2, height: 2 } })).toThrow();
    expect(() => validateMesh({ ...triangle(), map: { data: new Uint8Array(16), width: 0, height: 2 } })).toThrow();
    expect(() => validateMesh({ ...triangle(), normalMap: { data: new Uint8Array(4), width: 2, height: 2 } })).toThrow();
    expect(() => validateMesh({ ...triangle(), normalMap: { data: new Uint8Array(16), width: -2, height: 2 } })).toThrow();
    expect(() => validateMesh({ ...triangle(), alphaTest: 1.5 })).toThrow();
  });
  it('binds uvs, maps and alphaTest into geometry and material', () => {
    const scene = new MeshScene();
    scene.update([{
      ...triangle(),
      uvs: new Float32Array([0, 0, 1, 0, 0.5, 1]),
      map: { data: new Uint8Array(16).fill(255), width: 2, height: 2 },
      alphaTest: 0.5,
    }]);
    const mesh = scene.group.children[0] as import('three').Mesh<import('three').BufferGeometry, import('three').MeshStandardMaterial>;
    expect(mesh.geometry.getAttribute('uv').count).toBe(3);
    expect(mesh.material.map).not.toBeNull();
    expect(mesh.material.alphaTest).toBe(0.5);
    // Cutout stays opaque-sorted so depth writes correctly.
    expect(mesh.material.transparent).toBe(false);
    scene.dispose();
  });
  it('applies mapWrap and mapFilter to the map texture', () => {
    const scene = new MeshScene();
    scene.update([{
      ...triangle(),
      uvs: new Float32Array([0, 0, 1, 0, 0.5, 1]),
      map: { data: new Uint8Array(16).fill(255), width: 2, height: 2 },
      mapWrap: 'repeat',
      mapFilter: 'linear',
    }]);
    const mesh = scene.group.children[0] as import('three').Mesh<import('three').BufferGeometry, import('three').MeshStandardMaterial>;
    const map = mesh.material.map!;
    expect(map.wrapS).toBe(RepeatWrapping);
    expect(map.wrapT).toBe(RepeatWrapping);
    expect(map.magFilter).toBe(LinearFilter);
    expect(map.minFilter).toBe(LinearMipmapLinearFilter);
    expect(map.generateMipmaps).toBe(true);
    scene.dispose();
  });
  it('rejects malformed mapWrap and mapFilter values', () => {
    expect(() => validateMesh({ ...triangle(), mapWrap: 'mirror' as never })).toThrow();
    expect(() => validateMesh({ ...triangle(), mapFilter: 'cubic' as never })).toThrow();
  });
  it('binds normalMap sharing mapWrap/mapFilter and disposes it on replace', () => {
    const scene = new MeshScene();
    scene.update([{
      ...triangle(),
      uvs: new Float32Array([0, 0, 1, 0, 0.5, 1]),
      normalMap: { data: new Uint8Array(16).fill(255), width: 2, height: 2 },
      mapWrap: 'repeat',
      mapFilter: 'linear',
    }]);
    const mesh = scene.group.children[0] as import('three').Mesh<import('three').BufferGeometry, import('three').MeshStandardMaterial>;
    const normalMap = mesh.material.normalMap!;
    expect(normalMap.wrapS).toBe(RepeatWrapping);
    expect(normalMap.wrapT).toBe(RepeatWrapping);
    expect(normalMap.magFilter).toBe(LinearFilter);
    expect(normalMap.minFilter).toBe(LinearMipmapLinearFilter);
    const normalDisposed = vi.fn();
    normalMap.addEventListener('dispose', normalDisposed);
    scene.update([triangle()]);
    expect(normalDisposed).toHaveBeenCalledTimes(1);
    scene.dispose();
  });
  it('disposes the map texture when the mesh is replaced', () => {
    const scene = new MeshScene();
    scene.update([{ ...triangle(), uvs: new Float32Array([0, 0, 1, 0, 0.5, 1]), map: { data: new Uint8Array(16), width: 2, height: 2 } }]);
    const mesh = scene.group.children[0] as import('three').Mesh<import('three').BufferGeometry, import('three').MeshStandardMaterial>;
    const textureDisposed = vi.fn();
    mesh.material.map!.addEventListener('dispose', textureDisposed);
    scene.update([triangle()]);
    expect(textureDisposed).toHaveBeenCalledTimes(1);
    scene.dispose();
  });
  it('owns cloned buffers and retains geometry through selection changes', () => {
    const input = triangle();
    const scene = new MeshScene(); scene.update([input]);
    const mesh = scene.group.children[0] as import('three').Mesh;
    input.positions[0] = 99;
    expect(mesh.geometry.getAttribute('position').getX(0)).toBe(-1);
    scene.setSelection(['panel']);
    expect(scene.group.children[0]).toBe(mesh);
    expect((mesh.material as import('three').MeshStandardMaterial).emissive.getHex()).not.toBe(0);
    scene.setSelection([]);
    expect((mesh.material as import('three').MeshStandardMaterial).emissive.getHex()).toBe(0);
    scene.dispose();
  });
  it('renders instance transforms in one InstancedMesh and replaces changed counts', () => {
    const scene = new MeshScene();
    scene.update([{
      ...triangle(),
      instances: [
        { position: [1, 2, 3], rotation: [0, Math.PI / 2, 0], scale: [2, 3, 4] },
        { position: [-1, 0, 0] },
      ],
    }]);
    const mesh = scene.group.children[0];
    expect(mesh).toBeInstanceOf(InstancedMesh);
    const instances = mesh as InstancedMesh;
    expect(instances.count).toBe(2);
    const matrix = instances.getMatrixAt(0, new Matrix4());
    expect(matrix.elements[12]).toBeCloseTo(1);
    expect(matrix.elements[13]).toBeCloseTo(2);
    expect(matrix.elements[14]).toBeCloseTo(3);
    expect(matrix.elements[0]).toBeCloseTo(0);
    expect(matrix.elements[5]).toBeCloseTo(3);
    expect(matrix.elements[10]).toBeCloseTo(0);
    expect(instances.instanceMatrix.version).toBeGreaterThan(0);
    const geometryDisposed = vi.fn();
    const materialDisposed = vi.fn();
    instances.geometry.addEventListener('dispose', geometryDisposed);
    const material = Array.isArray(instances.material) ? instances.material[0] : instances.material;
    material.addEventListener('dispose', materialDisposed);
    scene.update([{ ...triangle(), instances: [{ position: [4, 0, 0] }] }]);
    expect(scene.group.children[0]).toBeInstanceOf(InstancedMesh);
    expect((scene.group.children[0] as InstancedMesh).count).toBe(1);
    expect(geometryDisposed).toHaveBeenCalledTimes(1);
    expect(materialDisposed).toHaveBeenCalledTimes(1);
    scene.dispose();
  });
  it('preserves the old scene if any replacement input is invalid', () => {
    const scene = new MeshScene(); scene.update([triangle()]);
    const old = scene.group.children[0];
    expect(() => scene.update([{ ...triangle(), positions: new Float32Array([NaN]) }])).toThrow();
    expect(scene.group.children[0]).toBe(old);
    scene.dispose();
  });
  it('releases geometry and material on replacement and idempotent disposal', () => {
    const scene = new MeshScene(); scene.update([triangle()]);
    const mesh = scene.group.children[0] as import('three').Mesh;
    const geometryDisposed = vi.fn(); const materialDisposed = vi.fn();
    mesh.geometry.addEventListener('dispose', geometryDisposed);
    (mesh.material as import('three').Material).addEventListener('dispose', materialDisposed);
    scene.update([{ ...triangle(), revision: 8 }]);
    expect(geometryDisposed).toHaveBeenCalledTimes(1); expect(materialDisposed).toHaveBeenCalledTimes(1);
    const replacement = scene.group.children[0] as import('three').Mesh;
    const replacementDisposed = vi.fn(); replacement.geometry.addEventListener('dispose', replacementDisposed);
    scene.dispose(); scene.dispose();
    expect(replacementDisposed).toHaveBeenCalledTimes(1);
    expect(scene.group.children).toHaveLength(0);
  });
  it('resolves the live object for a gizmo target by entity id', () => {
    const scene = new MeshScene();
    scene.update([triangle(), { ...triangle(), entityId: 'other' }]);
    expect(scene.objectFor('panel')).toBe(scene.group.children[0]);
    expect(scene.objectFor('other')).toBe(scene.group.children[1]);
    expect(scene.objectFor('missing')).toBeUndefined();
    // Replacement publications return the new object instance.
    scene.update([{ ...triangle(), revision: 8 }]);
    expect(scene.objectFor('panel')).toBe(scene.group.children[0]);
    expect(scene.objectFor('other')).toBeUndefined();
    scene.dispose();
  });
  it('raycasts the presented entity revision and excludes hidden meshes', () => {
    const scene = new MeshScene(); scene.update([triangle()]);
    const camera = new PerspectiveCamera(45, 1, 0.1, 100); camera.position.z = 5; camera.updateMatrixWorld();
    const ray = new Raycaster(); ray.setFromCamera(new Vector2(0, 0), camera);
    expect(scene.pick(ray)).toMatchObject({ entityId: 'panel', revision: 7, point: [0, 0, 0] });
    scene.update([{ ...triangle(), revision: 8, visible: false }]);
    expect(scene.pick(ray)).toBeNull(); scene.dispose();
  });
});
