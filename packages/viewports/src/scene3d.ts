import { Box3, BufferAttribute, BufferGeometry, DataTexture, DoubleSide, Euler, Group, InstancedMesh, LinearFilter, LinearMipmapLinearFilter, Matrix4, Mesh, MeshStandardMaterial, Quaternion, RepeatWrapping, RGBAFormat, Raycaster, Vector3 } from 'three';
import type { MeshDescriptor, Pick3D, TextureSource } from './types';

export function validateMesh(mesh: MeshDescriptor): void {
  const fail = (message: string): never => { throw new Error(`Mesh ${mesh.entityId || '(unnamed)'}: ${message}`); };
  if (!mesh.entityId) fail('entity ID is required');
  if (typeof mesh.revision !== 'string' && (typeof mesh.revision !== 'number' || !Number.isFinite(mesh.revision))) fail('revision must be a string or finite number');
  if (!(mesh.positions instanceof Float32Array) || mesh.positions.length < 9 || mesh.positions.length % 3) fail('positions must contain complete vertices for at least one triangle');
  if (mesh.positions.some(value => !Number.isFinite(value))) fail('positions must be finite');
  if (mesh.indices) {
    if (!(mesh.indices instanceof Uint16Array || mesh.indices instanceof Uint32Array) || !mesh.indices.length || mesh.indices.length % 3) fail('indices must contain complete triangles');
    if (mesh.indices.some(index => index >= mesh.positions.length / 3)) fail('index is outside the position buffer');
  } else if (mesh.positions.length % 9) fail('nonindexed positions must contain complete triangles');
  if (mesh.normals && (!(mesh.normals instanceof Float32Array) || mesh.normals.length !== mesh.positions.length || mesh.normals.some(value => !Number.isFinite(value)))) fail('normals must match positions and be finite');
  if (mesh.uvs && (!(mesh.uvs instanceof Float32Array) || mesh.uvs.length !== (mesh.positions.length / 3) * 2 || mesh.uvs.some(value => !Number.isFinite(value)))) fail('uvs must contain two finite values per vertex');
  if (mesh.map && (!Number.isInteger(mesh.map.width) || !Number.isInteger(mesh.map.height) || mesh.map.width < 1 || mesh.map.height < 1 || !(mesh.map.data instanceof Uint8Array) || mesh.map.data.length !== mesh.map.width * mesh.map.height * 4)) fail('map must be RGBA8 data matching width * height * 4');
  if (mesh.normalMap && (!Number.isInteger(mesh.normalMap.width) || !Number.isInteger(mesh.normalMap.height) || mesh.normalMap.width < 1 || mesh.normalMap.height < 1 || !(mesh.normalMap.data instanceof Uint8Array) || mesh.normalMap.data.length !== mesh.normalMap.width * mesh.normalMap.height * 4)) fail('normalMap must be RGBA8 data matching width * height * 4');
  if (mesh.alphaTest !== undefined && (!Number.isFinite(mesh.alphaTest) || mesh.alphaTest < 0 || mesh.alphaTest > 1)) fail('alphaTest must be between zero and one');
  if (mesh.mapWrap !== undefined && mesh.mapWrap !== 'clamp' && mesh.mapWrap !== 'repeat') fail('mapWrap must be "clamp" or "repeat"');
  if (mesh.mapFilter !== undefined && mesh.mapFilter !== 'nearest' && mesh.mapFilter !== 'linear') fail('mapFilter must be "nearest" or "linear"');
  for (const vector of Object.values(mesh.transform ?? {})) if (vector && (vector.length !== 3 || vector.some(value => !Number.isFinite(value)))) fail('transform must contain three finite values');
  if (mesh.opacity !== undefined && (!Number.isFinite(mesh.opacity) || mesh.opacity < 0 || mesh.opacity > 1)) fail('opacity must be between zero and one');
  if (typeof mesh.color === 'number' && (!Number.isInteger(mesh.color) || mesh.color < 0 || mesh.color > 0xffffff)) fail('numeric color must be an RGB integer');
  if (mesh.instances) {
    for (const instance of mesh.instances) {
      for (const vector of [instance.position, instance.rotation, instance.scale]) if (vector && (vector.length !== 3 || vector.some((value: number) => !Number.isFinite(value)))) fail('instances must contain three finite values');
    }
  }
}
type RenderMesh = Mesh<BufferGeometry, MeshStandardMaterial> | InstancedMesh<BufferGeometry, MeshStandardMaterial>;
function release(mesh: RenderMesh): void { mesh.material.map?.dispose(); mesh.material.normalMap?.dispose(); mesh.geometry.dispose(); mesh.material.dispose(); }
/** DataTexture for a bound map: flipY stays false — v=0 addresses the top
 *  row (glTF UV origin). Owned by the material, disposed in `release`. */
function ownedTexture(source: TextureSource, wrap: MeshDescriptor['mapWrap'], filter: MeshDescriptor['mapFilter']): DataTexture {
  const texture = new DataTexture(source.data.slice(), source.width, source.height, RGBAFormat);
  if (wrap === 'repeat') texture.wrapS = texture.wrapT = RepeatWrapping;
  if (filter === 'linear') {
    texture.magFilter = LinearFilter;
    texture.minFilter = LinearMipmapLinearFilter;
    texture.generateMipmaps = true;
  }
  texture.needsUpdate = true;
  return texture;
}
/** Owns CPU/GPU resources; caller buffers are cloned at publication. No renderer required. */
export class MeshScene {
  readonly group = new Group();
  private selected = new Set<string>();
  private disposed = false;
  update(descriptors: readonly MeshDescriptor[]): void {
    if (this.disposed) throw new Error('Mesh scene is disposed');
    const ids = new Set<string>();
    for (const descriptor of descriptors) {
      validateMesh(descriptor);
      if (ids.has(descriptor.entityId)) throw new Error(`Duplicate mesh entity ID: ${descriptor.entityId}`);
      ids.add(descriptor.entityId);
    }
    const staged: RenderMesh[] = [];
    try {
      for (const descriptor of descriptors) {
        const geometry = new BufferGeometry();
        const material = new MeshStandardMaterial({ color: descriptor.color ?? 0x9daec1, side: DoubleSide, roughness: 0.75, metalness: 0.05, opacity: descriptor.opacity ?? 1, transparent: (descriptor.opacity ?? 1) < 1, wireframe: descriptor.wireframe ?? false, alphaTest: descriptor.alphaTest ?? 0 });
        const mesh = descriptor.instances ? new InstancedMesh(geometry, material, descriptor.instances.length) : new Mesh(geometry, material);
        staged.push(mesh);
        geometry.setAttribute('position', new BufferAttribute(descriptor.positions.slice(), 3));
        if (descriptor.indices) geometry.setIndex(new BufferAttribute(descriptor.indices.slice(), 1));
        if (descriptor.normals) geometry.setAttribute('normal', new BufferAttribute(descriptor.normals.slice(), 3));
        else geometry.computeVertexNormals();
        if (descriptor.uvs) geometry.setAttribute('uv', new BufferAttribute(descriptor.uvs.slice(), 2));
        if (descriptor.map) material.map = ownedTexture(descriptor.map, descriptor.mapWrap, descriptor.mapFilter);
        if (descriptor.normalMap) material.normalMap = ownedTexture(descriptor.normalMap, descriptor.mapWrap, descriptor.mapFilter);
        geometry.computeBoundingBox(); geometry.computeBoundingSphere();
        mesh.userData = { entityId: descriptor.entityId, revision: descriptor.revision };
        mesh.visible = descriptor.visible !== false;
        if (descriptor.transform?.position) mesh.position.fromArray(descriptor.transform.position);
        if (descriptor.transform?.rotation) mesh.rotation.set(...descriptor.transform.rotation);
        if (descriptor.transform?.scale) mesh.scale.fromArray(descriptor.transform.scale);
        if (descriptor.instances && mesh instanceof InstancedMesh) {
          const matrix = new Matrix4();
          const quaternion = new Quaternion();
          const position = new Vector3();
          const rotation = new Euler();
          const scale = new Vector3();
          for (const [index, instance] of descriptor.instances.entries()) {
            position.fromArray(instance.position ?? [0, 0, 0]);
            rotation.set(...(instance.rotation ?? [0, 0, 0]));
            scale.fromArray(instance.scale ?? [1, 1, 1]);
            quaternion.setFromEuler(rotation);
            matrix.compose(position, quaternion, scale);
            mesh.setMatrixAt(index, matrix);
          }
          mesh.instanceMatrix.needsUpdate = true;
          mesh.computeBoundingSphere();
        }
      }
    } catch (error) { staged.forEach(release); throw error; }
    for (const child of this.group.children) release(child as RenderMesh);
    this.group.clear();
    if (staged.length) this.group.add(...staged);
    this.setSelection([...this.selected]); this.group.updateMatrixWorld(true);
  }
  setSelection(ids: readonly string[]): void {
    this.selected = new Set(ids);
    for (const child of this.group.children) {
      const mesh = child as RenderMesh;
      mesh.material.emissive.setHex(this.selected.has(mesh.userData.entityId) ? 0x225588 : 0);
      mesh.material.emissiveIntensity = 0.7;
    }
  }
  /** The live scene object for a published entity, e.g. a gizmo target. */
  objectFor(entityId: string): RenderMesh | undefined {
    return this.group.children.find(
      mesh => mesh.userData.entityId === entityId,
    ) as RenderMesh | undefined;
  }
  bounds(selectionOnly = false): Box3 {
    this.group.updateMatrixWorld(true);
    const bounds = new Box3();
    for (const mesh of this.group.children) if (mesh.visible && (!selectionOnly || this.selected.has(mesh.userData.entityId))) bounds.expandByObject(mesh);
    return bounds;
  }
  pick(ray: Raycaster): Pick3D | null {
    this.group.updateMatrixWorld(true);
    const hit = ray.intersectObjects(this.group.children.filter(mesh => mesh.visible), false)[0];
    return hit ? { entityId: hit.object.userData.entityId, revision: hit.object.userData.revision, point: hit.point.toArray(), faceIndex: hit.faceIndex ?? null } : null;
  }
  dispose(): void {
    if (this.disposed) return;
    for (const child of this.group.children) release(child as RenderMesh);
    this.group.clear(); this.selected.clear(); this.disposed = true;
  }
}
