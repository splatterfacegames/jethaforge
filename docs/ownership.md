# Library ownership

The user-selected rule is: **the library owns everything that is not Atelier-specific**. A reusable responsibility belongs here even when Atelier is its only current consumer. An application can supply configuration, callbacks or extensions without copying the infrastructure that hosts them.

| Shared library owns | Application supplies |
| --- | --- |
| Shell, docking, tabs, floating panels, saved layouts, menus, hotbox, palette, settings, dialogs, notifications, themes and accessibility | Workspace presets, panel registrations, vocabulary, action/menu entries and setting definitions |
| 2D/3D rendering, camera controls, picking, selection overlays, resource lifecycle, generic gizmos and tool-session infrastructure | Domain geometry, scene/document correspondence, specialized tools and semantic edit operations |
| Native/browser/headless host interfaces, window creation/ownership/recovery, files, credentials and process supervision | Project authority connection, capability requirements, domain executors and document shutdown rules |
| FlatBuffers compiler/generation, validation, binary/JSON bridge, common records and portability fixtures | Versioned domain `.fbs` roots, semantic validators and immutable action catalog registrations |
| Commands, shortcuts, selection references, discovery, view sessions and history/undo interfaces | Domain handlers, exact targets/revisions and inverse/compensation semantics |
| Durable operations, jobs/attempts, cancellation, events, reconnection and progress machinery | Meaningful execution stages, actual engines/stop evidence, budgets and domain result interpretation |
| Immutable artifacts, content hashes, snapshots, cache/reference/availability infrastructure | Source model, dependency declarations, format compatibility and validation profiles |
| Generic geometry, transforms, topology queries, projection, tessellation and numerical utilities | Pattern/seam/construction meaning and garment-specific constraints or other application semantics |
| Import/export plumbing, asset/library navigation, diagnostics, logging, profiling and test harness | Format/domain adapters and product acceptance cases |

Atelier owns pattern digitization and interpretation, sewing and garment components, inclusive sizing/alteration, mannequin meaning and fit intent, fabric models/calibration, cloth authoring workflows, production packages and game-garment baking qualification. Reusable parts of future engines and adapters move into this library when their responsibility is generic. Domain-specific schema records cannot enter the common control schema to simplify one call site.

Ownership does not require a universal database or domain object model. The shared store operates on opaque validated bytes and explicit identities; each app controls its authority and storage root. The shared host transfers panel ownership while each app synchronizes its document through its service. Shared viewports receive render descriptors and revision-bound references while apps interpret selection and edits.

External engines and established libraries remain dependencies. This repository owns their reusable integration rather than duplicating them. The table is a complete responsibility boundary, not an implemented-feature checklist: [status](status.md) identifies actual code, test evidence and remaining framework work.
