# Shared 2D and 3D viewport work order

User requirement: game-development tools share actual 2D/3D viewports through this library. Generic camera, scene presentation, picking and lifecycle belong here; app-specific garment/translation/game/mesh authoring operations do not.

Own `packages/viewports/` and `docs/viewports-status.md`. Root owns dependency manifests/build wiring; request required dependencies promptly. Three.js 0.185.1 and matching @types/three 0.185.4 are available in Atelier; root installs them in the shared library.

## 3D

Export a reusable `Viewport3D` React component with a renderer/controller boundary. Consume explicit revision-bound mesh descriptors containing stable entity IDs, typed position/index/normal buffers, material/color/visibility, transforms and selected IDs. These are in-process render inputs, not a new serialized domain model. Support real Three.js rendering, perspective/orthographic camera selection, orbit/pan/zoom, fit-all/fit-selection, resize, grid/axis display, picking callback with exact entity/revision references, and selection highlight. App supplies semantic callbacks/tools; no hard-coded simulation or garment behavior.

Validate buffer lengths/indices/finite quantities before upload and report errors. Retain ownership until replacement/dispose; release geometries/materials/controls/renderer/listeners on unmount and don't recreate the renderer on every selection or frame update. Handle WebGL creation failure visibly with an error callback. Animation/frame publication runs outside React reconciliation; expose an imperative controller for frame/mesh updates if useful. Scene world +Y up and -Z forward by default, configurable labels/units.

## 2D

Export a reusable `Viewport2D` with world-to-screen transforms, pan/zoom about cursor, fit bounds, configurable grid/units, viewport resize, pointer-to-world conversion, picking/selection and overlay/tool extension points. Consume revision-bound paths/polylines with stable IDs and optional control point presentation; support holes/closed shapes without changing domain geometry. Draw generic scene data supplied by apps; UI snapping or pointer previews must not mutate an authoritative document. Provide point/drag callbacks for the owning app to commit through its operation handler. SVG or canvas are acceptable when the choice and performance limits are explicit.

## Tests

Write meaningful tests first for coordinate round trips and zoom-about-cursor invariance, fit bounds/aspect, picking with stable revision/entity, malformed mesh rejection, selection/resource update behavior and disposal. Exercise actual 3D renderer in browser when feasible; Node tests must not claim GPU rendering. Root will add a real Atelier consumer and browser integration. Document component props/controller methods and which behavior was actually verified.

Keep reusable files focused. Do not import Atelier models or the UI shell. React/Three dependencies should remain explicit peer/runtime dependencies; root handles package exports under `@jethac/tools-frontend-stack/viewports`.
