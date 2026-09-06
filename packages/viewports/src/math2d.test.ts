import { describe, expect, it } from 'vitest';
import { fitBounds2D, screenToWorld, worldToScreen, zoomAt, pickPath } from './math2d';

describe('2D viewport coordinates', () => {
  it('round trips points with translated and scaled cameras', () => {
    const camera = { x: 120, y: -30, zoom: 2.5 };
    expect(worldToScreen({ x: 4, y: 8 }, camera)).toEqual({ x: 130, y: -10 });
    expect(screenToWorld({ x: 130, y: -10 }, camera)).toEqual({ x: 4, y: 8 });
  });
  it('keeps the world point beneath the cursor while zooming', () => {
    const next = zoomAt({ x: 100, y: 40, zoom: 2 }, { x: 120, y: 80 }, 4);
    expect(next).toEqual({ x: 80, y: 0, zoom: 4 });
    expect(screenToWorld({ x: 120, y: 80 }, next)).toEqual({ x: 10, y: 20 });
  });
  it('fits wide bounds without clipping in a tall viewport', () => {
    expect(fitBounds2D({ minX: -10, minY: 0, maxX: 30, maxY: 10 }, { width: 200, height: 400 }, 20)).toEqual({ x: 60, y: 180, zoom: 4 });
  });
  it('rejects invalid transforms instead of publishing NaN', () => {
    expect(() => zoomAt({ x: 0, y: 0, zoom: 1 }, { x: 0, y: 0 }, NaN)).toThrow();
    expect(() => fitBounds2D({ minX: 2, minY: 0, maxX: 1, maxY: 1 }, { width: 100, height: 100 })).toThrow();
  });
  it('picks exact entity revisions while respecting holes and screen tolerance', () => {
    const outer = [{ x: 0, y: 0 }, { x: 10, y: 0 }, { x: 10, y: 10 }, { x: 0, y: 10 }];
    const hole = [{ x: 3, y: 3 }, { x: 7, y: 3 }, { x: 7, y: 7 }, { x: 3, y: 7 }];
    const paths = [{ entityId: 'a', revision: 9, points: outer, holes: [hole], closed: true }];
    expect(pickPath(paths, { x: 1, y: 1 }, 0.1)).toMatchObject({ entityId: 'a', revision: 9 });
    expect(pickPath(paths, { x: 5, y: 5 }, 0.1)).toBeNull();
    expect(pickPath(paths, { x: 10.05, y: 5 }, 0.1)).toMatchObject({ entityId: 'a', revision: 9 });
  });
});
