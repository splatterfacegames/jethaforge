import { useEffect, useRef, useState } from 'react';
import { ThreeViewportController } from './controller3d';
import { viewportControlStyle, viewportDisabledControlStyle } from './controlStyles';
import type { Viewport3DProps } from './types';

export function Viewport3D(props: Viewport3DProps) {
  const host = useRef<HTMLDivElement>(null);
  const controller = useRef<ThreeViewportController | null>(null);
  const publishedMeshes = useRef<Viewport3DProps['meshes'] | null>(null);
  const latest = useRef(props); latest.current = props;
  const [error, setError] = useState<string | null>(null);
  const report = (cause: unknown) => {
    const value = cause instanceof Error ? cause : new Error(String(cause));
    setError(value.message); latest.current.onError?.(value);
  };
  useEffect(() => {
    let instance: ThreeViewportController | null = null;
    try {
      instance = new ThreeViewportController(host.current!, {
        camera: latest.current.camera,
        onPick: hit => latest.current.onPick?.(hit),
        onTransform: event => latest.current.onTransform?.(event),
        onError: report,
      });
      controller.current = instance;
      instance.updateMeshes(latest.current.meshes); publishedMeshes.current = latest.current.meshes;
      instance.setSelection(latest.current.selectedIds ?? []);
      instance.setHelpers(latest.current.grid !== false, latest.current.axes !== false);
      instance.setGizmo(latest.current.gizmo ?? null);
      instance.fitAll(); latest.current.onReady?.(instance); setError(null);
    } catch (cause) { report(cause); }
    return () => { instance?.dispose(); controller.current = null; publishedMeshes.current = null; };
  }, []);
  useEffect(() => {
    if (!controller.current || publishedMeshes.current === props.meshes) return;
    try { controller.current.updateMeshes(props.meshes); publishedMeshes.current = props.meshes; setError(null); }
    catch (cause) { report(cause); }
  }, [props.meshes]);
  useEffect(() => { controller.current?.setSelection(props.selectedIds ?? []); }, [props.selectedIds]);
  useEffect(() => { controller.current?.setCamera(props.camera ?? 'perspective'); }, [props.camera]);
  useEffect(() => { controller.current?.setHelpers(props.grid !== false, props.axes !== false); }, [props.grid, props.axes]);
  useEffect(() => { controller.current?.setGizmo(props.gizmo ?? null); }, [props.gizmo]);
  const labels = props.axisLabels ?? { x: 'X', y: 'Y', z: 'Z' };
  return <div className={props.className} style={{ position: 'relative', width: '100%', height: '100%', minHeight: 180, overflow: 'hidden', background: '#161c23', ...props.style }}>
    <div ref={host} style={{ position: 'absolute', inset: 0 }} />
    <div style={{ position: 'absolute', left: 8, top: 8, display: 'flex', gap: 4 }}>
      <button type="button" style={viewportControlStyle} onClick={() => controller.current?.fitAll()}>Fit all</button>
      <button type="button" style={props.selectedIds?.length ? viewportControlStyle : viewportDisabledControlStyle} onClick={() => controller.current?.fitSelection()} disabled={!props.selectedIds?.length}>Fit selection</button>
    </div>
    <div style={{ position: 'absolute', bottom: 8, left: 8, color: '#b9c4d0', font: '11px sans-serif', pointerEvents: 'none' }}>
      {labels.x} / +{labels.y} up / −{labels.z} forward{props.units ? ` · ${props.units}` : ''} · Drag: orbit · Right drag: pan · Wheel: zoom
    </div>
    {error && <div role="alert" style={{ position: 'absolute', inset: '48px 12px auto', padding: 12, color: '#ffd9d9', background: '#45272d' }}>3D viewport unavailable: {error}</div>}
    {props.children}
  </div>;
}
