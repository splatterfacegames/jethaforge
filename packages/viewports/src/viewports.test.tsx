import { act, fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { Viewport2D } from './Viewport2D';
import { Viewport3D } from './Viewport3D';
import type { Drag2D, Viewport2DController } from './types';

class TestPointerEvent extends MouseEvent {
  readonly pointerId: number;
  constructor(type: string, init: PointerEventInit = {}) { super(type, init); this.pointerId = init.pointerId ?? 1; }
}

it('shows a visible error and reports unavailable WebGL', () => {
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
  vi.spyOn(console, 'error').mockImplementation(() => {});
  const errors: Error[] = [];
  render(<Viewport3D meshes={[]} onError={error => errors.push(error)} />);
  expect(screen.getByRole('alert')).toHaveTextContent(/3D viewport unavailable/);
  expect(errors[0]).toBeInstanceOf(Error);
});

it('presents holes and reports app-owned draw points without changing geometry', () => {
  vi.stubGlobal('PointerEvent', TestPointerEvent);
  const path = { entityId: 'outline', revision: 'r2', closed: true, points: [{ x: 0, y: 0 }, { x: 100, y: 0 }, { x: 100, y: 100 }], holes: [[{ x: 5, y: 5 }, { x: 10, y: 5 }, { x: 10, y: 10 }]] };
  const original = JSON.stringify(path);
  let controller!: Viewport2DController;
  const points: unknown[] = [];
  const { container } = render(<Viewport2D paths={[path]} tool="draw" onReady={value => { controller = value; }} onPoint={event => points.push(event.point)} />);
  act(() => controller.setCamera({ x: 0, y: 0, zoom: 1 }));
  const svg = screen.getByRole('application', { name: '2D viewport' });
  fireEvent.pointerDown(svg, { clientX: 20, clientY: 30, pointerId: 1, button: 0 });
  fireEvent.pointerUp(svg, { clientX: 20, clientY: 30, pointerId: 1, button: 0 });
  expect(container.querySelector('[data-entity-id="outline"]')).toHaveAttribute('fill-rule', 'evenodd');
  expect(JSON.stringify(path)).toBe(original);
  expect(points).toEqual([{ x: 20, y: 30 }]);
  expect(controller.worldToScreen({ x: 20, y: 30 })).toEqual({ x: 20, y: 30 });
  vi.unstubAllGlobals();
});

it('retains the revision picked at drag start across scene publication', () => {
  vi.stubGlobal('PointerEvent', TestPointerEvent);
  let controller!: Viewport2DController;
  const drags: Drag2D[] = [];
  const path = { entityId: 'line', revision: 1, points: [{ x: 0, y: 0 }, { x: 100, y: 0 }] };
  const { rerender } = render(<Viewport2D paths={[path]} onReady={value => { controller = value; }} onDrag={event => drags.push(event)} />);
  act(() => controller.setCamera({ x: 0, y: 0, zoom: 1 }));
  const svg = screen.getByRole('application', { name: '2D viewport' });
  fireEvent.pointerDown(svg, { clientX: 20, clientY: 0, pointerId: 1, button: 0 });
  rerender(<Viewport2D paths={[{ ...path, revision: 2 }]} onDrag={event => drags.push(event)} />);
  fireEvent.pointerMove(svg, { clientX: 40, clientY: 20, pointerId: 1, button: 0 });
  fireEvent.pointerUp(svg, { clientX: 40, clientY: 20, pointerId: 1, button: 0 });
  expect(drags.map(event => event.phase)).toEqual(['start', 'move', 'end']);
  expect(drags[2]).toMatchObject({ hit: { entityId: 'line', revision: 1 }, start: { x: 20, y: 0 }, point: { x: 40, y: 20 } });
  vi.unstubAllGlobals();
});

it('pans without authoring callbacks and preserves the cursor point when wheeling', () => {
  vi.stubGlobal('PointerEvent', TestPointerEvent);
  let controller!: Viewport2DController;
  const drag = vi.fn(); const point = vi.fn();
  render(<Viewport2D paths={[]} onReady={value => { controller = value; }} onDrag={drag} onPoint={point} />);
  act(() => controller.setCamera({ x: 0, y: 0, zoom: 2 }));
  const svg = screen.getByRole('application', { name: '2D viewport' });
  fireEvent.pointerDown(svg, { clientX: 10, clientY: 10, button: 2 });
  fireEvent.pointerMove(svg, { clientX: 40, clientY: 30, button: 2 });
  fireEvent.pointerUp(svg, { clientX: 40, clientY: 30, button: 2 });
  expect(controller.getCamera()).toEqual({ x: 30, y: 20, zoom: 2 });
  fireEvent.wheel(svg, { clientX: 50, clientY: 40, deltaY: -100 });
  expect(controller.screenToWorld({ x: 50, y: 40 }).x).toBeCloseTo(10);
  expect(controller.screenToWorld({ x: 50, y: 40 }).y).toBeCloseTo(10);
  expect(drag).not.toHaveBeenCalled(); expect(point).not.toHaveBeenCalled();
  vi.unstubAllGlobals();
});
