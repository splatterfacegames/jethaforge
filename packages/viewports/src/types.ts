import type { CSSProperties, ReactNode } from 'react';

export type Revision = string | number;
export interface EntityReference { entityId: string; revision: Revision }
export interface Point2D { x: number; y: number }
export interface Bounds2D { minX: number; minY: number; maxX: number; maxY: number }
export interface Camera2D { x: number; y: number; zoom: number }
export type Vector3Tuple = readonly [number, number, number];
export interface MeshInstance {
  position?: Vector3Tuple;
  rotation?: Vector3Tuple;
  scale?: Vector3Tuple;
}
/** RGBA8 pixels for a mesh color map, row-major with the top row first.
 *  `v = 0` addresses the top row (glTF UV origin). */
export interface TextureSource {
  data: Uint8Array;
  width: number;
  height: number;
}
export interface MeshDescriptor extends EntityReference {
  positions: Float32Array;
  indices?: Uint16Array | Uint32Array;
  normals?: Float32Array;
  /** UV coordinates, two per vertex ([u,v] pairs; v=0 is the top row). */
  uvs?: Float32Array;
  /** Base color map sampled by `uvs`; multiplied with `color` when both are set. */
  map?: TextureSource;
  /** Tangent-space normal map sampled by `uvs` (RGBA8, OpenGL +Y — the glTF
   *  convention). Like glTF viewers, the renderer derives the tangent frame
   *  from screen-space derivatives when the geometry has no TANGENT. */
  normalMap?: TextureSource;
  /** Alpha-cutout threshold in [0,1] applied to `map` (0/undefined = off).
   *  Cutout stays opaque-sorted and depth-writing — no `transparent` needed. */
  alphaTest?: number;
  /** Wrap mode applied to bound maps (`map`/`normalMap`) on both axes.
   *  'repeat' tiles the texture for UVs outside [0,1] (e.g. world-scale
   *  bark/tile coordinates); default 'clamp' keeps the edge-texel smear. */
  mapWrap?: 'clamp' | 'repeat';
  /** Min/mag filter for bound maps (`map`/`normalMap`). 'linear' enables
   *  trilinear mipmap filtering for smoother minification; default
   *  'nearest' (crisp, unfiltered). */
  mapFilter?: 'nearest' | 'linear';
  color?: string | number;
  opacity?: number;
  visible?: boolean;
  wireframe?: boolean;
  transform?: { position?: Vector3Tuple; rotation?: Vector3Tuple; scale?: Vector3Tuple };
  /** Per-instance local transforms rendered from the same prototype geometry. */
  instances?: readonly MeshInstance[];
}
export interface Pick3D extends EntityReference { point: [number, number, number]; faceIndex: number | null }
export type CameraMode = 'perspective' | 'orthographic';
export type Gizmo3DMode = 'translate' | 'rotate' | 'scale';
export interface Gizmo3DOptions {
  /** Published mesh entity the gizmo manipulates; null detaches the gizmo. */
  target: string | null;
  mode: Gizmo3DMode;
  space?: 'world' | 'local';
  /** Snap increments: world units / degrees / scale factor. */
  snap?: { translation?: number; rotationDegrees?: number; scale?: number };
}
/**
 * Gizmo drag stream. The gizmo moves the mesh object live; the app owns
 * whether a drag commits to its document on `end`. `transform` reports the
 * entity's local TRS with rotation as XYZ Euler radians, matching
 * `MeshDescriptor.transform`.
 */
export interface Transform3D extends EntityReference {
  phase: 'start' | 'move' | 'end';
  transform: { position: [number, number, number]; rotation: [number, number, number]; scale: [number, number, number] };
}
export interface Viewport3DController {
  updateMeshes(meshes: readonly MeshDescriptor[]): void;
  setSelection(ids: readonly string[]): void;
  fitAll(): void;
  fitSelection(): void;
  setCamera(mode: CameraMode): void;
  setGizmo(gizmo: Gizmo3DOptions | null): void;
  dispose(): void;
}
export interface Viewport3DProps {
  meshes: readonly MeshDescriptor[];
  selectedIds?: readonly string[];
  camera?: CameraMode;
  grid?: boolean;
  axes?: boolean;
  units?: string;
  axisLabels?: { x: string; y: string; z: string };
  gizmo?: Gizmo3DOptions | null;
  onPick?: (hit: Pick3D | null) => void;
  onTransform?: (event: Transform3D) => void;
  onError?: (error: Error) => void;
  onReady?: (controller: Viewport3DController) => void;
  className?: string;
  style?: CSSProperties;
  children?: ReactNode;
}
export interface PathDescriptor extends EntityReference {
  points: readonly Point2D[];
  holes?: readonly (readonly Point2D[])[];
  closed?: boolean;
  controlPoints?: readonly Point2D[];
  stroke?: string;
  fill?: string;
  visible?: boolean;
}
export interface Pick2D extends EntityReference { point: Point2D }
export interface Pointer2D {
  point: Point2D;
  screen: Point2D;
  hit: Pick2D | null;
  shiftKey: boolean;
  altKey: boolean;
  ctrlKey: boolean;
  metaKey: boolean;
}
export interface Drag2D extends Pointer2D { start: Point2D; phase: 'start' | 'move' | 'end' | 'cancel' }
export interface Viewport2DController {
  fitAll(): void;
  fitBounds(bounds: Bounds2D): void;
  setCamera(camera: Camera2D): void;
  getCamera(): Camera2D;
  screenToWorld(point: Point2D): Point2D;
  worldToScreen(point: Point2D): Point2D;
}
export interface Viewport2DProps {
  paths: readonly PathDescriptor[];
  selectedIds?: readonly string[];
  grid?: boolean | { spacing?: number; color?: string };
  units?: string;
  showControlPoints?: boolean;
  tool?: 'select' | 'pan' | 'draw';
  onPick?: (hit: Pick2D | null) => void;
  onPoint?: (event: Pointer2D) => void;
  onPointerMove?: (event: Pointer2D) => void;
  onDrag?: (event: Drag2D) => void;
  onCameraChange?: (camera: Camera2D) => void;
  onReady?: (controller: Viewport2DController) => void;
  onError?: (error: Error) => void;
  /** SVG children in world coordinates, useful for app-owned previews. */
  renderOverlay?: (context: { camera: Camera2D; size: { width: number; height: number } }) => ReactNode;
  className?: string;
  style?: CSSProperties;
  children?: ReactNode;
}
