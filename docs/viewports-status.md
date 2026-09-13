# Shared viewports

Import from `@jethac/tools-frontend-stack/viewports`. React and Three.js remain explicit dependencies; these components do not import app models or the workbench UI shell. The root build publishes the viewport entry and TypeScript declarations.

## 3D

`Viewport3D` owns a persistent `ThreeViewportController`, a real Three.js `WebGLRenderer`, `OrbitControls`, cameras, scene, lights, grid, and axis helpers. React publishes render inputs and callbacks; animation runs through `requestAnimationFrame` outside React reconciliation. Selection and camera prop changes do not recreate the renderer. World coordinates are +Y up, −Z forward; transform rotation is XYZ Euler radians.

```tsx
import { Viewport3D, type MeshDescriptor } from '@jethac/tools-frontend-stack/viewports';

const meshes: MeshDescriptor[] = [{
  entityId: 'mesh-17', revision: 42,
  positions: new Float32Array([-1, -1, 0, 1, -1, 0, 0, 1, 0]),
  color: '#87aaca',
}];

<Viewport3D
  meshes={meshes}
  selectedIds={['mesh-17']}
  camera="perspective"
  units="m"
  onPick={hit => selectEntity(hit)}
  onError={error => reportViewportError(error)}
/>
```

`MeshDescriptor` has `entityId: string`, `revision: string | number`, `positions: Float32Array`, optional `indices: Uint16Array | Uint32Array`, matching optional `normals: Float32Array`, optional `uvs: Float32Array` (two values per vertex, v=0 top row / glTF origin), optional `map`/`normalMap: { data: Uint8Array; width; height }` (RGBA8 base color multiplied with `color`, and tangent-space normal in OpenGL +Y), optional `alphaTest` in [0,1] (opaque-sorted alpha cutout), `mapWrap` (`clamp`/`repeat`) and `mapFilter` (`nearest`/`linear`) applied to bound maps, `color: string | number`, `opacity` in [0,1], `visible`, `wireframe`, and `transform: { position?, rotation?, scale? }`, whose values are three-number tuples. Unindexed positions describe complete triangles. These are in-process render descriptors, not an authoritative domain schema.

Buffers are validated before upload, copied at publication, retained until replacement/disposal, and never mutated in the app. Missing normals are computed on the owned geometry. Input validation rejects invalid buffer types, incomplete triangles, out-of-range indices, nonfinite quantities, malformed UVs/maps, invalid opacity/alphaTest and duplicate/empty IDs. Each `updateMeshes` publishes a complete replacement atomically; invalid input retains the previous scene. Each accepted publication creates owned geometries/materials/textures and disposes the replaced ones. Callers should publish a new array when React props change. High-frequency producers may use `updateMeshes` directly; it still copies buffers and replaces geometry, so benchmark large animated meshes before using this path at frame rate.

Props:

| Prop | Behavior |
| --- | --- |
| `meshes` | Required complete render snapshot |
| `selectedIds` | Controlled highlight by stable entity ID |
| `camera` | `perspective` (default) or `orthographic`; framing preserved when switching |
| `grid`, `axes` | Helpers enabled by default; grid is a 20-unit reference plane |
| `units`, `axisLabels: {x,y,z}` | Display labels; do not rescale geometry |
| `onPick(hit)` | Entity ID, exact presented revision, world point tuple, triangle face index; `null` for background |
| `gizmo` | Optional `Gizmo3DOptions`: `target` entity id, `mode` (`translate`/`rotate`/`scale`), `space` (`world`/`local`), `snap` (`translation`/`rotationDegrees`/`scale`); `null` detaches |
| `onTransform(event)` | `Transform3D` drag stream: `phase` `start`/`move`/`end`, entity reference, and the target's local TRS (Euler radians). The gizmo moves the rendered object live; the app decides whether `end` commits through its operation handler |
| `onError(error)` | Validation, rendering, creation, and context-loss errors |
| `onReady(controller)` | Called after mount and initial scene fit; retain the controller for frame publication |
| `className`, `style`, `children` | Container styling and app-owned overlay UI |

`Viewport3DController` exposes `updateMeshes(meshes)`, `setSelection(ids)`, `fitAll()`, `fitSelection()`, `setCamera(mode)`, `setGizmo(gizmo)`, and idempotent `dispose()`. The component disposes automatically; an app using the standalone `ThreeViewportController(host, options)` must dispose it. Standalone options are `camera`, `onPick`, `onTransform`, and `onError`; `setHelpers(grid, axes)` is also available on the concrete controller. Imperative validation errors throw; React prop publication catches errors and displays them.

The gizmo is a Three.js `TransformControls` bound to the published scene object for `target`. Orbit controls and click picking are suppressed while a gizmo drag is active. `MeshScene.objectFor(entityId)` exposes the live scene object, and a mesh publication re-attaches the gizmo to the replacement object so the drag target survives a document refresh mid-session. Gizmo interaction is verified by unit tests at the `MeshScene` boundary only; pointer-driven gizmo drags are not exercised in Node (no WebGL) and need browser verification by the consuming app.

Left drag or one touch orbits; right drag pans; wheel/middle drag zooms. OrbitControls also handles its standard two-finger gesture. Click picking uses a four-pixel movement threshold and raycasts visible meshes only. Fit-all and fit-selection buttons use visible world-space bounds and the current aspect ratio. Resize updates the drawing buffer and projections. Disposal cancels animation, disconnects resize/event listeners and controls, disposes mesh/helper/renderer resources, releases the context, and removes the canvas. WebGL creation failure has a visible alert and callback. Context loss pauses rendering; restoration restarts the loop. The loss alert remains until a successful prop publication or remount.

## 2D

`Viewport2D` uses SVG, with +X right and +Y down. `Camera2D = { x, y, zoom }` maps `screen = world * zoom + translation` in CSS pixels. The viewport owns presentation only. Pointer callbacks give world coordinates for the app to pass through its own operation handler; no callback applies edits automatically.

```tsx
<Viewport2D
  paths={[{ entityId: 'outline-2', revision: 42, points, holes, closed: true }]}
  selectedIds={selectedIds}
  tool="draw"
  units="mm"
  grid={{ spacing: 10 }}
  onPoint={({ point }) => submitPointOperation(point)}
  onDrag={event => updateAppTool(event)}
  renderOverlay={({ camera }) => preview && (
    <circle cx={preview.x} cy={preview.y} r={4 / camera.zoom} fill="orange" />
  )}
/>
```

`PathDescriptor` contains `entityId`, `revision`, `points: readonly {x,y}[]`, optional `closed`, `holes` (arrays of point rings), `controlPoints`, `stroke`, `fill`, and `visible`. Holes require closed paths. Rings use SVG's even-odd rule, including matching hole-aware picking; input winding is preserved. This version presents polylines and closed polygon rings, not Bézier curve authoring. Treat published path descriptors as immutable and supply a new array when replacing them.

Props:

| Prop | Behavior |
| --- | --- |
| `paths` | Required complete render snapshot |
| `selectedIds` | Controlled highlight by stable entity ID |
| `grid` | Enabled by default; `false` hides; `{ spacing, color }` customizes it. Density adapts in powers of two for readable zoom levels |
| `units` | Display label only |
| `showControlPoints` | Displays `controlPoints` or path vertices as constant-size handles |
| `tool` | `select` (default), `pan`, or `draw` |
| `onPick(hit)` | `{entityId, revision, point}` or null; six-screen-pixel edge tolerance; latest drawn path wins |
| `onPoint(event)` | Primary click in draw mode |
| `onPointerMove(event)` | Point, screen point, current hit, modifier keys |
| `onDrag(event)` | Pointer data plus `start` and `phase: start | move | end | cancel`; hit reference is captured at drag start even if a new revision arrives |
| `onCameraChange(camera)` | Pan/zoom/fit/resize publication |
| `onReady(controller)` | Controller after initial sizing and fit |
| `onError(error)` | Invalid path input; an alert is also shown |
| `renderOverlay({camera,size})` | SVG content in world coordinates; intended for app previews and tools |
| `className`, `style`, `children` | Container styling and app-owned HTML overlays |

`Viewport2DController` exposes `fitAll()`, `fitBounds(bounds)`, `setCamera(camera)`, `getCamera()`, `screenToWorld(point)`, and `worldToScreen(point)`. Bounds are `{minX,minY,maxX,maxY}`; points are relative to the SVG's top-left. Numeric helper exports provide these transforms, `zoomAt`, `fitBounds2D`, `pathBounds`, `pickPath`, and validators without React. Invalid imperative camera/bounds inputs throw.

Right/middle drag always pans; primary drag pans in pan mode. Wheel zoom preserves the world point beneath the cursor. F or Fit all fits visible path bounds. Resize preserves the world point at the viewport center. Selection is controlled by the app. Pointer previews and drag callbacks never mutate supplied paths. The renderer removes its resize and native wheel listeners on unmount.

SVG keeps overlays and vector styling straightforward for tool-scale scenes. Reconciliation, DOM path generation and CPU picking scale with the number of points; no claim is made for million-point scenes or frame-rate mesh streaming. No performance benchmark has been run. A canvas backend can implement the same descriptor/controller boundary later.

## Polygon mesh presentation

`triangulatePath(path: PathDescriptor): MeshDescriptor` converts a closed simple polygon with disjoint interior holes to a flat XY mesh at Z=0, with +Z normals and consistently wound triangle indices. It uses Three.js `ShapeUtils.triangulateShape` (Earcut), supports concave outlines and either ring winding, and retains the exact entity ID/revision. Optional `fill` becomes mesh color (except `none`), and `visible` is preserved. Apps can add their own `transform` to arrange the returned mesh in a 3D scene.

The helper owns new Float32 position/normal buffers and Uint16/Uint32 index buffers. Original rings remain unchanged; a repeated closing endpoint is removed on copies. Validation checks the actual Float32 coordinates and rejects overflow, collapsed edges, open paths, degenerate rings, self-intersections, touching/crossing rings, exterior holes, and nested/overlapping holes. It also checks the resulting triangle area against outer-minus-hole area. Topology validation is quadratic in edge count and intended for tool-scale outlines; this helper is not a general polygon repair or Boolean engine. Curves must be sampled by the app before publication.

## Verification evidence

At initial component implementation, `npx vitest run packages/viewports` passed 14 tests and `npm run typecheck` passed. With polygon triangulation added, the viewport suite contains 17 passing tests. Tests were introduced before the corresponding math, scene, and component modules; initial runs failed because those modules did not yet exist. The suite uses real Three.js CPU geometry, material disposal events, world transforms and raycasting, plus jsdom interaction tests. It verifies coordinate round trips, cursor zoom invariance, 2D fit/aspect, holes, exact entity/revision picking, malformed meshes, atomic scene rejection, cloned buffer ownership, selection without geometry replacement, replacement/disposal, unavailable-WebGL reporting, point callbacks, stable drag revisions, and pan separation from authoring callbacks. Triangulation tests check a concave L's area and missing corner, hole area and 25 ray misses inside the hole for both windings, unchanged source coordinates, exact references, and malformed topology/Float32 collapse rejection.

These Node/jsdom tests **do not exercise GPU rendering**, real OrbitControls gestures, actual ResizeObserver layout, context loss/restoration, or GPU memory measurements. Browser verification of the actual Atelier consumer is a separate integration task owned by the coordinator. No browser/GPU result is claimed here.
