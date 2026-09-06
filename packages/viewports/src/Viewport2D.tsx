import { useEffect, useId, useMemo, useRef, useState } from 'react';
import type { PointerEvent as ReactPointerEvent } from 'react';
import { viewportControlStyle } from './controlStyles';
import { fitBounds2D, pathBounds, pickPath, screenToWorld, validateCamera2D, validatePaths, worldToScreen, zoomAt } from './math2d';
import type { Camera2D, PathDescriptor, Point2D, Pointer2D, Viewport2DController, Viewport2DProps } from './types';

function pathData(path: PathDescriptor): string {
  return [path.points, ...(path.holes ?? [])].filter(ring => ring.length).map(ring => `M ${ring.map(point => `${point.x} ${point.y}`).join(' L ')}${path.closed ? ' Z' : ''}`).join(' ');
}
interface Gesture {
  id: number; startScreen: Point2D; start: Point2D; camera: Camera2D; event: Pointer2D; pan: boolean; moved: boolean;
}
/** SVG implementation for tool-scale paths; +X right, +Y down. App overlays use world coordinates. */
export function Viewport2D(props: Viewport2DProps) {
  const svg = useRef<SVGSVGElement>(null);
  const latest = useRef(props); latest.current = props;
  const [camera, setCameraState] = useState<Camera2D>({ x: 0, y: 0, zoom: 1 });
  const cameraRef = useRef(camera);
  const [size, setSize] = useState({ width: 640, height: 360 });
  const sizeRef = useRef(size);
  const [error, setError] = useState<string | null>(null);
  const gesture = useRef<Gesture | null>(null);
  const gridId = useId().replace(/:/g, '');
  const validated = useMemo(() => {
    try { validatePaths(props.paths); return { paths: props.paths, error: null }; }
    catch (cause) { return { paths: [] as readonly PathDescriptor[], error: cause instanceof Error ? cause : new Error(String(cause)) }; }
  }, [props.paths]);
  const pathsRef = useRef(validated.paths); pathsRef.current = validated.paths;
  const report = (cause: unknown) => {
    const value = cause instanceof Error ? cause : new Error(String(cause));
    setError(value.message); latest.current.onError?.(value);
  };
  const setCamera = (next: Camera2D) => {
    validateCamera2D(next);
    cameraRef.current = { ...next }; setCameraState(cameraRef.current); latest.current.onCameraChange?.({ ...next });
  };
  const controller = useRef<Viewport2DController | null>(null);
  if (!controller.current) controller.current = {
    fitAll: () => { const bounds = pathBounds(pathsRef.current); if (bounds) setCamera(fitBounds2D(bounds, sizeRef.current)); },
    fitBounds: bounds => setCamera(fitBounds2D(bounds, sizeRef.current)),
    setCamera,
    getCamera: () => ({ ...cameraRef.current }),
    screenToWorld: point => screenToWorld(point, cameraRef.current),
    worldToScreen: point => worldToScreen(point, cameraRef.current),
  };
  useEffect(() => { if (validated.error) report(validated.error); else setError(null); }, [validated]);
  useEffect(() => {
    const element = svg.current!;
    const resize = () => {
      const rect = element.getBoundingClientRect();
      if (rect.width <= 0 || rect.height <= 0) return;
      const previous = sizeRef.current;
      sizeRef.current = { width: rect.width, height: rect.height }; setSize(sizeRef.current);
      // Preserve the world point at the viewport center when its dimensions change.
      setCamera({ ...cameraRef.current, x: cameraRef.current.x + (rect.width - previous.width) / 2, y: cameraRef.current.y + (rect.height - previous.height) / 2 });
    };
    resize(); controller.current!.fitAll(); latest.current.onReady?.(controller.current!);
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(resize);
    observer?.observe(element); window.addEventListener('resize', resize);
    const wheel = (event: WheelEvent) => {
      event.preventDefault(); const rect = element.getBoundingClientRect();
      const delta = event.deltaY * (event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? rect.height : 1);
      setCamera(zoomAt(cameraRef.current, { x: event.clientX - rect.left, y: event.clientY - rect.top }, cameraRef.current.zoom * Math.exp(Math.max(-20, Math.min(20, -delta * 0.001)))));
    };
    element.addEventListener('wheel', wheel, { passive: false });
    return () => { observer?.disconnect(); window.removeEventListener('resize', resize); element.removeEventListener('wheel', wheel); };
  }, []);
  function pointer(event: ReactPointerEvent<SVGSVGElement>): Pointer2D {
    const rect = event.currentTarget.getBoundingClientRect();
    const screen = { x: event.clientX - rect.left, y: event.clientY - rect.top };
    const point = screenToWorld(screen, cameraRef.current);
    return { point, screen, hit: pickPath(pathsRef.current, point, 6 / cameraRef.current.zoom), shiftKey: event.shiftKey, altKey: event.altKey, ctrlKey: event.ctrlKey, metaKey: event.metaKey };
  }
  function down(event: ReactPointerEvent<SVGSVGElement>) {
    if (gesture.current || ![0, 1, 2].includes(event.button)) return;
    event.preventDefault(); event.currentTarget.focus();
    const data = pointer(event);
    const pan = props.tool === 'pan' || event.button !== 0;
    gesture.current = { id: event.pointerId, startScreen: data.screen, start: data.point, camera: { ...cameraRef.current }, event: data, pan, moved: false };
    event.currentTarget.setPointerCapture?.(event.pointerId);
    if (!pan) latest.current.onDrag?.({ ...data, start: data.point, phase: 'start' });
  }
  function move(event: ReactPointerEvent<SVGSVGElement>) {
    const data = pointer(event); latest.current.onPointerMove?.(data);
    const active = gesture.current; if (!active || active.id !== event.pointerId) return;
    const dx = data.screen.x - active.startScreen.x, dy = data.screen.y - active.startScreen.y;
    active.moved ||= Math.hypot(dx, dy) > 3;
    if (active.pan) setCamera({ ...active.camera, x: active.camera.x + dx, y: active.camera.y + dy });
    else latest.current.onDrag?.({ ...data, hit: active.event.hit, start: active.start, phase: 'move' });
  }
  function finish(event: ReactPointerEvent<SVGSVGElement>, cancelled = false) {
    const active = gesture.current; if (!active || active.id !== event.pointerId) return;
    gesture.current = null;
    if (event.currentTarget.hasPointerCapture?.(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
    const data = pointer(event);
    if (!active.pan) {
      latest.current.onDrag?.({ ...data, hit: active.event.hit, start: active.start, phase: cancelled ? 'cancel' : 'end' });
      const moved = active.moved || Math.hypot(data.screen.x - active.startScreen.x, data.screen.y - active.startScreen.y) > 3;
      if (!cancelled && !moved) {
        if (latest.current.tool === 'draw') latest.current.onPoint?.(data);
        else latest.current.onPick?.(active.event.hit);
      }
    }
  }
  const selected = new Set(props.selectedIds ?? []);
  const grid = typeof props.grid === 'object' ? props.grid : {};
  const baseSpacing = grid.spacing && Number.isFinite(grid.spacing) && grid.spacing > 0 ? grid.spacing : 10;
  const spacing = baseSpacing * 2 ** Math.ceil(Math.log2(16 / (baseSpacing * camera.zoom)));
  const step = spacing * camera.zoom;
  return <div className={props.className} style={{ position: 'relative', width: '100%', height: '100%', minHeight: 180, overflow: 'hidden', background: '#161c23', ...props.style }}>
    <svg ref={svg} role="application" aria-label="2D viewport" tabIndex={0} style={{ display: 'block', width: '100%', height: '100%', minHeight: 180, touchAction: 'none', cursor: props.tool === 'pan' ? 'grab' : props.tool === 'draw' ? 'crosshair' : 'default' }}
      onPointerDown={down} onPointerMove={move} onPointerUp={event => finish(event)} onPointerCancel={event => finish(event, true)} onLostPointerCapture={event => finish(event, true)} onContextMenu={event => event.preventDefault()}
      onKeyDown={event => { if (event.key.toLowerCase() === 'f') { event.preventDefault(); controller.current!.fitAll(); } }}>
      {props.grid !== false && <><defs><pattern id={gridId} width={step} height={step} x={camera.x % step} y={camera.y % step} patternUnits="userSpaceOnUse"><path d={`M ${step} 0 H 0 V ${step}`} fill="none" stroke={grid.color ?? '#303943'} strokeWidth={1} /></pattern></defs><rect width="100%" height="100%" fill={`url(#${gridId})`} pointerEvents="none" /></>}
      <g transform={`translate(${camera.x} ${camera.y}) scale(${camera.zoom})`}>
        {validated.paths.filter(path => path.visible !== false).map(path => <g key={path.entityId}>
          <path data-entity-id={path.entityId} data-revision={path.revision} d={pathData(path)} fillRule="evenodd" fill={path.closed ? path.fill ?? '#263d4c' : 'none'} stroke={selected.has(path.entityId) ? '#6fc8ff' : path.stroke ?? '#bdcbd8'} strokeWidth={selected.has(path.entityId) ? 2.5 : 1.5} vectorEffect="non-scaling-stroke" />
          {props.showControlPoints && (path.controlPoints ?? path.points).map((point, index) => <circle key={index} cx={point.x} cy={point.y} r={3 / camera.zoom} fill="#d9e7f1" stroke="#16232d" strokeWidth={1 / camera.zoom} />)}
        </g>)}
        {props.renderOverlay?.({ camera, size })}
      </g>
    </svg>
    <button type="button" onClick={() => controller.current!.fitAll()} style={{ ...viewportControlStyle, position: 'absolute', top: 8, left: 8 }}>Fit all</button>
    <div style={{ position: 'absolute', bottom: 8, left: 8, color: '#b9c4d0', font: '11px sans-serif', pointerEvents: 'none' }}>+X right / +Y down{props.units ? ` · ${props.units}` : ''} · Grid {Number(spacing.toPrecision(4))} · Right drag: pan · Wheel: zoom · F: fit</div>
    {error && <div role="alert" style={{ position: 'absolute', inset: '48px 12px auto', padding: 12, color: '#ffd9d9', background: '#45272d' }}>2D viewport: {error}</div>}
    {props.children}
  </div>;
}
