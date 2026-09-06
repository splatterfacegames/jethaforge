import { ShapeUtils, Vector2 } from 'three';
import { validatePaths } from './math2d';
import { validateMesh } from './scene3d';
import type { MeshDescriptor, PathDescriptor, Point2D } from './types';

const cross = (a: Point2D, b: Point2D, c: Point2D) => (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
function area(ring: readonly Point2D[]): number {
  // Subtract a local origin to avoid cancellation for translated outlines.
  let sum = 0;
  for (let i = 1; i < ring.length - 1; i++) sum += cross(ring[0], ring[i], ring[i + 1]);
  return sum / 2;
}
function onSegment(a: Point2D, b: Point2D, point: Point2D): boolean {
  return cross(a, b, point) === 0 && point.x >= Math.min(a.x, b.x) && point.x <= Math.max(a.x, b.x) && point.y >= Math.min(a.y, b.y) && point.y <= Math.max(a.y, b.y);
}
function intersects(a: Point2D, b: Point2D, c: Point2D, d: Point2D): boolean {
  const abC = cross(a, b, c), abD = cross(a, b, d), cdA = cross(c, d, a), cdB = cross(c, d, b);
  return ((abC > 0 && abD < 0 || abC < 0 && abD > 0) && (cdA > 0 && cdB < 0 || cdA < 0 && cdB > 0)) ||
    onSegment(a, b, c) || onSegment(a, b, d) || onSegment(c, d, a) || onSegment(c, d, b);
}
function contains(ring: readonly Point2D[], point: Point2D): boolean {
  let result = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const a = ring[i], b = ring[j];
    if ((a.y > point.y) !== (b.y > point.y) && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x) result = !result;
  }
  return result;
}
function copyRing(points: readonly Point2D[], fail: (message: string) => never): Vector2[] {
  // Validate the coordinates that will actually reach the Float32 GPU buffer.
  const repeatedEnd = points.length > 1 && points[0].x === points[points.length - 1].x && points[0].y === points[points.length - 1].y;
  const ring = (repeatedEnd ? points.slice(0, -1) : points).map(point => new Vector2(Math.fround(point.x), Math.fround(point.y)));
  if (ring.length < 3) fail('each ring needs at least three distinct vertices');
  for (let i = 0; i < ring.length; i++) {
    if (!Number.isFinite(ring[i].x) || !Number.isFinite(ring[i].y)) fail('coordinates exceed Float32 range');
    if (ring[i].equals(ring[(i + 1) % ring.length])) fail('ring has a zero-length edge at Float32 precision');
    for (let j = i + 1; j < ring.length; j++) {
      if (j === i + 1 || i === 0 && j === ring.length - 1) continue;
      if (intersects(ring[i], ring[(i + 1) % ring.length], ring[j], ring[(j + 1) % ring.length])) fail('rings must not self-intersect or touch themselves');
    }
    const previous = ring[(i + ring.length - 1) % ring.length], next = ring[(i + 1) % ring.length];
    if (cross(previous, ring[i], next) === 0 && (onSegment(previous, ring[i], next) || onSegment(ring[i], next, previous))) fail('ring edges must not double back');
  }
  if (!Number.isFinite(area(ring)) || area(ring) === 0) fail('rings must have nonzero area');
  return ring;
}

/** Triangulate a simple closed polygon with disjoint interior holes into owned XY/+Z buffers.
 * Uses Three.ShapeUtils (Earcut). Topology validation is quadratic, intended for tool-scale outlines.
 * Throws on invalid topology, degenerate rings, or geometry lost at Float32 precision.
 */
export function triangulatePath(path: PathDescriptor): MeshDescriptor {
  validatePaths([path]);
  const fail = (message: string): never => { throw new Error(`Path ${path.entityId}: ${message}`); };
  if (!path.closed) fail('triangulation requires a closed path');
  const contour = copyRing(path.points, fail);
  const holes = (path.holes ?? []).map(hole => copyRing(hole, fail));
  const rings = [contour, ...holes];
  for (let i = 0; i < rings.length; i++) for (let j = i + 1; j < rings.length; j++) {
    const a = rings[i], b = rings[j];
    for (let ai = 0; ai < a.length; ai++) for (let bi = 0; bi < b.length; bi++) {
      if (intersects(a[ai], a[(ai + 1) % a.length], b[bi], b[(bi + 1) % b.length])) fail('rings must not intersect or touch');
    }
    if (i > 0 && (contains(a, b[0]) || contains(b, a[0]))) fail('holes must not overlap or nest');
  }
  for (const hole of holes) if (!contains(contour, hole[0])) fail('holes must lie inside the outer ring');
  const faces = ShapeUtils.triangulateShape(contour, holes);
  const vertices = rings.flat();
  const positions = new Float32Array(vertices.length * 3);
  const normals = new Float32Array(vertices.length * 3);
  vertices.forEach((point, index) => { positions[index * 3] = point.x; positions[index * 3 + 1] = point.y; normals[index * 3 + 2] = 1; });
  const indices = vertices.length <= 65536 ? new Uint16Array(faces.length * 3) : new Uint32Array(faces.length * 3);
  let actualArea = 0;
  faces.forEach(([a, b, c], index) => {
    const signed = cross(vertices[a], vertices[b], vertices[c]);
    if (!Number.isFinite(signed) || signed === 0) fail('triangulation produced a degenerate triangle');
    indices.set(signed > 0 ? [a, b, c] : [a, c, b], index * 3);
    actualArea += Math.abs(signed) / 2;
  });
  const expectedArea = Math.abs(area(contour)) - holes.reduce((sum, hole) => sum + Math.abs(area(hole)), 0);
  if (expectedArea <= 0 || !faces.length || Math.abs(actualArea - expectedArea) > expectedArea * 1e-6) fail('triangulation does not cover the polygon area');
  const result: MeshDescriptor = {
    entityId: path.entityId, revision: path.revision, positions, indices, normals,
    visible: path.visible,
    ...(path.fill && path.fill !== 'none' ? { color: path.fill } : {}),
  };
  validateMesh(result);
  return result;
}
