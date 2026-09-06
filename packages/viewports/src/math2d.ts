import type { Bounds2D, Camera2D, PathDescriptor, Pick2D, Point2D } from './types';

function finite(...values: number[]) { if (values.some(value => !Number.isFinite(value))) throw new Error('Viewport coordinates must be finite'); }
export function validateCamera2D(camera: Camera2D): void {
  finite(camera.x, camera.y, camera.zoom);
  if (camera.zoom <= 0) throw new Error('Viewport zoom must be positive');
}
export function worldToScreen(point: Point2D, camera: Camera2D): Point2D {
  validateCamera2D(camera); finite(point.x, point.y);
  return { x: point.x * camera.zoom + camera.x, y: point.y * camera.zoom + camera.y };
}
export function screenToWorld(point: Point2D, camera: Camera2D): Point2D {
  validateCamera2D(camera); finite(point.x, point.y);
  return { x: (point.x - camera.x) / camera.zoom, y: (point.y - camera.y) / camera.zoom };
}
export function zoomAt(camera: Camera2D, cursor: Point2D, zoom: number): Camera2D {
  finite(zoom);
  if (zoom <= 0) throw new Error('Viewport zoom must be positive');
  const world = screenToWorld(cursor, camera);
  const bounded = Math.max(1e-6, Math.min(1e6, zoom));
  return { x: cursor.x - world.x * bounded, y: cursor.y - world.y * bounded, zoom: bounded };
}
export function fitBounds2D(bounds: Bounds2D, size: { width: number; height: number }, padding = 24): Camera2D {
  finite(bounds.minX, bounds.minY, bounds.maxX, bounds.maxY, size.width, size.height, padding);
  if (bounds.maxX < bounds.minX || bounds.maxY < bounds.minY || size.width <= 0 || size.height <= 0 || padding < 0) throw new Error('Invalid viewport bounds or size');
  const zoom = Math.max(1e-6, Math.min(1e6, Math.max(1, size.width - 2 * padding) / Math.max(1e-6, bounds.maxX - bounds.minX), Math.max(1, size.height - 2 * padding) / Math.max(1e-6, bounds.maxY - bounds.minY)));
  return { x: size.width / 2 - (bounds.minX + bounds.maxX) / 2 * zoom, y: size.height / 2 - (bounds.minY + bounds.maxY) / 2 * zoom, zoom };
}
export function validatePaths(paths: readonly PathDescriptor[]): void {
  const ids = new Set<string>();
  for (const path of paths) {
    if (!path.entityId || ids.has(path.entityId)) throw new Error('Path entity IDs must be nonempty and unique');
    ids.add(path.entityId);
    if (typeof path.revision !== 'string' && (typeof path.revision !== 'number' || !Number.isFinite(path.revision))) throw new Error('Path revision must be a string or finite number');
    for (const points of [path.points, ...(path.holes ?? []), path.controlPoints ?? []]) for (const point of points) finite(point.x, point.y);
    if (path.holes?.length && !path.closed) throw new Error('Holes require a closed path');
  }
}
export function pathBounds(paths: readonly PathDescriptor[]): Bounds2D | null {
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  for (const path of paths) if (path.visible !== false) for (const point of path.points) {
    minX = Math.min(minX, point.x); minY = Math.min(minY, point.y); maxX = Math.max(maxX, point.x); maxY = Math.max(maxY, point.y);
  }
  return minX === Infinity ? null : { minX, minY, maxX, maxY };
}
function inside(point: Point2D, ring: readonly Point2D[]): boolean {
  let result = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const a = ring[i], b = ring[j];
    if ((a.y > point.y) !== (b.y > point.y) && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x) result = !result;
  }
  return result;
}
function nearRing(point: Point2D, ring: readonly Point2D[], closed: boolean, tolerance: number): boolean {
  if (ring.length === 1) return Math.hypot(point.x - ring[0].x, point.y - ring[0].y) <= tolerance;
  for (let i = 0; i < ring.length - (closed ? 0 : 1); i++) {
    const a = ring[i], b = ring[(i + 1) % ring.length];
    const dx = b.x - a.x, dy = b.y - a.y;
    const t = Math.max(0, Math.min(1, ((point.x - a.x) * dx + (point.y - a.y) * dy) / (dx * dx + dy * dy || 1)));
    if (Math.hypot(point.x - a.x - t * dx, point.y - a.y - t * dy) <= tolerance) return true;
  }
  return false;
}
export function pickPath(paths: readonly PathDescriptor[], point: Point2D, tolerance = 0): Pick2D | null {
  for (let i = paths.length - 1; i >= 0; i--) {
    const path = paths[i]; if (path.visible === false) continue;
    const rings = [path.points, ...(path.holes ?? [])];
    const filled = path.closed && rings.reduce((value, ring) => inside(point, ring) ? !value : value, false);
    if (filled || rings.some(ring => nearRing(point, ring, !!path.closed, tolerance))) return { entityId: path.entityId, revision: path.revision, point: { ...point } };
  }
  return null;
}
