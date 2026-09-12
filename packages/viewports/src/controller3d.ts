import { AmbientLight, AxesHelper, Color, DirectionalLight, GridHelper, MathUtils, Mesh, OrthographicCamera, PerspectiveCamera, Raycaster, Scene, Sphere, Vector2, WebGLRenderer } from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { TransformControls } from 'three/addons/controls/TransformControls.js';
import { MeshScene } from './scene3d';
import type { CameraMode, Gizmo3DOptions, MeshDescriptor, Pick3D, Transform3D, Viewport3DController } from './types';

export interface Renderer3DOptions {
  camera?: CameraMode;
  onPick?: (hit: Pick3D | null) => void;
  onTransform?: (event: Transform3D) => void;
  onError?: (error: Error) => void;
}
/** Persistent renderer boundary. React only publishes inputs; frames stay outside reconciliation. */
export class ThreeViewportController implements Viewport3DController {
  private readonly renderer: WebGLRenderer;
  private readonly scene = new Scene();
  private readonly meshes = new MeshScene();
  private readonly grid = new GridHelper(20, 20, 0x53616f, 0x303943);
  private readonly axes = new AxesHelper(2);
  private readonly perspective = new PerspectiveCamera(45, 1, 0.01, 10000);
  private readonly orthographic = new OrthographicCamera(-5, 5, 5, -5, 0.01, 10000);
  private camera: PerspectiveCamera | OrthographicCamera;
  private controls: OrbitControls;
  private readonly observer?: ResizeObserver;
  private disposed = false;
  private frame = 0;
  private width = 1;
  private height = 1;
  private orthoHeight = 10;
  private pointerStart: { x: number; y: number; id: number } | null = null;
  private readonly pointers = new Set<number>();
  private gizmo: TransformControls | null = null;
  private gizmoTarget: string | null = null;
  private gizmoDragging = false;
  private readonly cleanups: (() => void)[] = [];

  constructor(private readonly host: HTMLElement, private readonly options: Renderer3DOptions = {}) {
    this.renderer = new WebGLRenderer({ antialias: true, alpha: false });
    this.renderer.setPixelRatio(Math.min(globalThis.devicePixelRatio || 1, 2));
    this.renderer.domElement.style.cssText = 'display:block;width:100%;height:100%;touch-action:none';
    this.renderer.domElement.setAttribute('aria-label', '3D scene');
    this.renderer.domElement.tabIndex = 0;
    host.appendChild(this.renderer.domElement);
    this.scene.background = new Color(0x161c23);
    this.scene.add(this.meshes.group, this.grid, this.axes, new AmbientLight(0xffffff, 1.8));
    const light = new DirectionalLight(0xffffff, 3); light.position.set(4, 8, 6); this.scene.add(light);
    this.camera = options.camera === 'orthographic' ? this.orthographic : this.perspective;
    this.camera.position.set(6, 5, 8);
    this.controls = this.createControls();
    this.listen(this.renderer.domElement, 'pointerdown', this.pointerDown);
    this.listen(this.renderer.domElement, 'pointerup', this.pointerUp);
    this.listen(this.renderer.domElement, 'pointercancel', this.pointerCancel);
    this.listen(this.renderer.domElement, 'webglcontextlost', this.contextLost);
    this.listen(this.renderer.domElement, 'webglcontextrestored', this.contextRestored);
    if (typeof ResizeObserver !== 'undefined') { this.observer = new ResizeObserver(() => this.resize()); this.observer.observe(host); }
    this.listen(window, 'resize', this.resize);
    this.resize(); this.frame = requestAnimationFrame(this.animate);
  }
  private listen(target: EventTarget, name: string, listener: EventListener): void {
    target.addEventListener(name, listener); this.cleanups.push(() => target.removeEventListener(name, listener));
  }
  private createControls(): OrbitControls {
    const controls = new OrbitControls(this.camera, this.renderer.domElement);
    controls.enableDamping = true; controls.dampingFactor = 0.12;
    controls.screenSpacePanning = true; controls.update(); return controls;
  }
  private animate = (): void => {
    if (this.disposed) return;
    try { this.controls.update(); this.renderer.render(this.scene, this.camera); }
    catch (error) { this.options.onError?.(error instanceof Error ? error : new Error(String(error))); return; }
    this.frame = requestAnimationFrame(this.animate);
  };
  private resize = (): void => {
    if (this.disposed) return;
    this.width = Math.max(1, this.host.clientWidth); this.height = Math.max(1, this.host.clientHeight);
    this.renderer.setSize(this.width, this.height, false);
    this.perspective.aspect = this.width / this.height; this.perspective.updateProjectionMatrix();
    const halfHeight = this.orthoHeight / 2;
    this.orthographic.left = -halfHeight * this.width / this.height;
    this.orthographic.right = halfHeight * this.width / this.height;
    this.orthographic.top = halfHeight; this.orthographic.bottom = -halfHeight; this.orthographic.updateProjectionMatrix();
  };
  private pointerDown = ((event: PointerEvent): void => {
    this.pointers.add(event.pointerId);
    if (this.pointers.size > 1) this.pointerStart = null;
    else if (event.button === 0) this.pointerStart = { x: event.clientX, y: event.clientY, id: event.pointerId };
  }) as EventListener;
  private pointerCancel = ((event: PointerEvent) => { this.pointers.delete(event.pointerId); this.pointerStart = null; }) as EventListener;
  private pointerUp = ((event: PointerEvent): void => {
    this.pointers.delete(event.pointerId);
    const start = this.pointerStart; this.pointerStart = null;
    if (this.gizmoDragging) return;
    if (!start || start.id !== event.pointerId || Math.hypot(event.clientX - start.x, event.clientY - start.y) > 4) return;
    const rect = this.renderer.domElement.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    const ray = new Raycaster(); this.camera.updateMatrixWorld();
    ray.setFromCamera(new Vector2((event.clientX - rect.left) / rect.width * 2 - 1, 1 - (event.clientY - rect.top) / rect.height * 2), this.camera);
    this.options.onPick?.(this.meshes.pick(ray));
  }) as EventListener;
  private contextLost = ((event: Event): void => {
    event.preventDefault(); cancelAnimationFrame(this.frame);
    this.options.onError?.(new Error('WebGL context was lost. The viewport will resume when it is restored.'));
  }) as EventListener;
  private contextRestored = (() => {
    if (!this.disposed) { cancelAnimationFrame(this.frame); this.frame = requestAnimationFrame(this.animate); }
  }) as EventListener;
  updateMeshes(meshes: readonly MeshDescriptor[]): void {
    this.meshes.update(meshes);
    // Publication replaces scene objects; re-point the gizmo at the new
    // instance of its target entity.
    if (this.gizmo && this.gizmoTarget) {
      const object = this.meshes.objectFor(this.gizmoTarget);
      if (object) this.gizmo.attach(object);
      else this.gizmo.detach();
    }
  }
  setSelection(ids: readonly string[]): void { this.meshes.setSelection(ids); }
  setHelpers(grid: boolean, axes: boolean): void { this.grid.visible = grid; this.axes.visible = axes; }
  private ensureGizmo(): TransformControls {
    if (this.gizmo) return this.gizmo;
    const gizmo = new TransformControls(this.camera, this.renderer.domElement);
    gizmo.addEventListener('dragging-changed', event => {
      this.gizmoDragging = event.value === true;
      this.controls.enabled = !this.gizmoDragging;
      this.emitTransform(this.gizmoDragging ? 'start' : 'end');
    });
    gizmo.addEventListener('objectChange', () => this.emitTransform('move'));
    this.scene.add(gizmo.getHelper());
    this.gizmo = gizmo;
    return gizmo;
  }
  private emitTransform(phase: Transform3D['phase']): void {
    const gizmo = this.gizmo;
    const object = gizmo?.object as Mesh | undefined;
    if (!gizmo || !object || !this.options.onTransform) return;
    this.options.onTransform({
      entityId: object.userData.entityId,
      revision: object.userData.revision,
      phase,
      transform: {
        position: object.position.toArray() as [number, number, number],
        rotation: [object.rotation.x, object.rotation.y, object.rotation.z],
        scale: object.scale.toArray() as [number, number, number],
      },
    });
  }
  setGizmo(options: Gizmo3DOptions | null): void {
    if (this.disposed) return;
    const gizmo = this.ensureGizmo();
    const object = options?.target ? this.meshes.objectFor(options.target) : undefined;
    this.gizmoTarget = object ? options!.target : null;
    if (object) gizmo.attach(object);
    else gizmo.detach();
    if (!options) return;
    gizmo.setMode(options.mode);
    gizmo.setSpace(options.space === 'local' ? 'local' : 'world');
    gizmo.setTranslationSnap(options.snap?.translation ?? null);
    gizmo.setRotationSnap(
      options.snap?.rotationDegrees !== undefined
        ? MathUtils.degToRad(options.snap.rotationDegrees)
        : null,
    );
    gizmo.setScaleSnap(options.snap?.scale ?? null);
  }
  fitAll(): void { this.fit(false); }
  fitSelection(): void { this.fit(true); }
  private fit(selection: boolean): void {
    if (this.disposed) return;
    const bounds = this.meshes.bounds(selection); if (bounds.isEmpty()) return;
    const sphere = bounds.getBoundingSphere(new Sphere()); const radius = Math.max(sphere.radius, 0.001);
    const vertical = this.perspective.fov * Math.PI / 360;
    const horizontal = Math.atan(Math.tan(vertical) * this.width / this.height);
    const distance = radius / Math.sin(Math.min(vertical, horizontal)) * 1.15;
    const direction = this.camera.position.clone().sub(this.controls.target).normalize();
    if (!direction.lengthSq()) direction.set(0, 0, 1);
    this.controls.target.copy(sphere.center);
    this.camera.position.copy(sphere.center).addScaledVector(direction, distance);
    this.camera.near = Math.max(0.0001, distance / 1000); this.camera.far = Math.max(100, distance + radius * 100);
    this.camera.zoom = 1;
    this.orthoHeight = radius * 2.3 / Math.min(1, this.width / this.height);
    this.resize(); this.camera.updateProjectionMatrix(); this.controls.update();
  }
  setCamera(mode: CameraMode): void {
    if (this.disposed) return;
    const next = mode === 'orthographic' ? this.orthographic : this.perspective;
    if (this.camera === next) return;
    const target = this.controls.target.clone(); const position = this.camera.position.clone();
    const distance = position.distanceTo(target);
    if (mode === 'orthographic') this.orthoHeight = 2 * distance * Math.tan(this.perspective.fov * Math.PI / 360) / this.perspective.zoom;
    else {
      const direction = position.clone().sub(target).normalize();
      position.copy(target).addScaledVector(direction, this.orthoHeight / this.orthographic.zoom / (2 * Math.tan(this.perspective.fov * Math.PI / 360)));
    }
    this.controls.dispose(); next.position.copy(position); next.zoom = 1; next.near = this.camera.near; next.far = this.camera.far;
    this.camera = next; this.controls = this.createControls(); this.controls.target.copy(target);
    if (this.gizmo) this.gizmo.camera = next;
    this.resize(); this.controls.update();
  }
  dispose(): void {
    if (this.disposed) return;
    this.disposed = true; this.pointers.clear(); this.pointerStart = null; cancelAnimationFrame(this.frame); this.observer?.disconnect();
    this.cleanups.forEach(cleanup => cleanup()); this.controls.dispose(); this.meshes.dispose();
    if (this.gizmo) {
      this.gizmo.detach();
      const helper = this.gizmo.getHelper();
      if (helper.parent) helper.parent.remove(helper);
      this.gizmo.dispose();
      this.gizmo = null;
    }
    this.grid.dispose(); this.axes.dispose(); this.scene.clear();
    this.renderer.dispose(); this.renderer.forceContextLoss(); this.renderer.domElement.remove();
  }
}
