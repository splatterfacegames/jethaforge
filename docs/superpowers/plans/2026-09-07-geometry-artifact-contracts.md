# Shared geometry artifacts and exact binary verification

Planning work order, 7 September 2026. This refines Gate 1 of Atelier's [body authority field map](D:/codex-workspaces/atelier/garment-authoring/docs/implementation/reports/body-authority-field-map.md). No production code, schema or generated output was changed while preparing it. The coordinator assigns the contract implementation after the current authoring archive review; the existing contract owner has not been assigned concurrent schema work by this document.

The deliverable is a published shared FlatBuffers contract for Float64 meshes, topology, rigs, complete skin influences and poses, plus exact binding dispatch and bounded binary verification. Atelier then consumes those published records in its own provider/body artifacts. Provider assets, anatomical landmarks, weight-conversion provenance, shape coefficients, body revisions and source operations remain Atelier-owned. This packet does not implement the body service/editor, imported models, animation, retargeting, simulation, normals or tangents.

## Existing evidence and release boundary

The shared source checkpoint inspected initially was `5afdd7497cc60d31f917e6e3d77ff6c90a098bcc`. Coordinate a final implementation base with the root; unrelated Store/worker/curve files are active. The body engine already consumes published mesh revision `d123efbda70477576dd59c83bbf4a7df2b57a56e` with real Float64 position/rig/skin math. There is currently no shared authoritative geometry FlatBuffers schema. `App.Control.V1.Frame` uses Float32 positions and renderer-oriented IDs and remains a renderer record.

The compiler pin is `v25.12.19-2026-02-06-03fffb2`, from `scripts/contracts/bootstrap.py`; its Windows archive SHA-256 is `68d51916873a3dbdaf7997ddfbbbfd6472b5907ffc62ccc9a88d146bbc0db87d`. Retain the existing Rust FlatBuffers `=25.12.19`, TypeScript `25.9.23`, and Python requirements lock. Do not upgrade a compiler/runtime as incidental work. Record the final BFBS, generated metadata, runtime closure and dependency hashes in the implementation report; none of the new descriptors has an assigned digest yet.

The following files are separate compatibility authorities and must remain unchanged: common-v1 archived schemas/readers, `crates/tools-frontend-contracts/src/releases/v1.rs`, `src/releases/v2/{mod,projection,preflight}.rs`, TypeScript `packages/contracts/src/releases/{v1,v2,common_v1}.ts`, their Python counterparts, and Atelier's retained foundations/authoring bundles. Runtime test fixtures under `schemas/runtime/tests/retained-*` are generated test inputs, not substitutes for a release archive. Keep existing operation `RegisteredCodec` struct fields and `CatalogDispatch` behavior source compatible; downstream retained registrations construct that public struct directly.

Existing runtime `ArtifactDescriptor` is in `ToolsFrontend.Runtime.V1`, with the frozen descriptor fields listed below. Its optional `descriptor` string is opaque metadata, not the complete schema/root binding. The runtime worker `BoundPayload` codec is JSON-mediated with a 1 MiB frame limit and cannot be reused as a 16 MiB artifact reader. Its limit and semantics stay unchanged.

## File ownership and dependency direction

The coordinator owns manifests, module exports, package exports and publication. One contract worker can implement Tasks 1–3 sequentially, then a different worker may implement Task 4 against their frozen APIs. An independent reviewer owns adversarial review. Do not overlap the current authoring archive owner.

| Boundary | Proposed files and responsibility |
| --- | --- |
| Generic raw verifier and payload dispatch | `crates/tools-frontend-contracts/src/{preflight,projection,payload}.rs`; `packages/contracts/src/{projection,raw,payload}.ts`; `packages/contracts/python/tools_frontend_contracts/{__init__,raw,payload}.py`; corresponding tests. Additive current APIs, frozen releases untouched. |
| BFBS-derived registrations/presence IDs | `scripts/contracts/generator.py`, new generator tests; optional metadata keys and generated `payloads.json`, `field_ids.rs`, `field-ids.ts`, `field_ids.py`. No hand-maintained app dispatch list. |
| Generic artifact reference schema | `schemas/artifacts/payload-reference.fbs`, `schemas/artifacts/generated/`; new `crates/tools-frontend-artifact-contracts/src/{lib,generated/*}.rs`, `packages/artifact-contracts/src/{index,generated/*}.ts`, `packages/artifact-contracts/python/`. This package depends on the existing runtime artifact bindings and common raw verifier. |
| Geometry schema and generated readers | `schemas/geometry/geometry.fbs`, `schemas/geometry/generated/`; new `crates/tools-frontend-geometry-contracts/src/{lib,generated/*}.rs`, `packages/geometry-contracts/src/{index,generated/*}.ts`, `packages/geometry-contracts/python/`. No provider dependency. |
| Mesh/rig wire conversion | `crates/tools-frontend-geometry-contracts/src/{mesh,rig,skin,pose,validation}.rs`, `tests/{binary,adversarial,engine_roundtrip}.rs`. Shared math crate supplies the Rust numerical types; conversion does not introduce another numerical implementation. |
| Deterministic generation/conformance | New `scripts/contracts/generate_geometry.py`, `generate_artifact_reference.py`; `schemas/geometry/tests/{fixtures,adversarial,test_contracts}.py`; binary fixtures and a manifest of exact expected bits/hashes. Update only the required build/package hooks. |

Dependency direction: common contracts → no mesh or Store; artifact contracts → common/runtime contracts; geometry contracts → common contracts + `tools-frontend-mesh`; Atelier body contracts → both shared artifact/geometry contracts. Store remains opaque to geometry/body payloads and stores its existing scalar descriptor metadata. Do not make mesh algorithms depend on wire schemas or on Atelier.

Root package hooks are `scripts/build.mjs` entrypoints, root `package.json` exports/files, each new package manifest, and existing TypeScript build inclusion. Add published `./geometry-contracts`, `./geometry-contracts/schema`, `./geometry-contracts/metadata`, `./geometry-contracts/python`, and corresponding `./artifact-contracts` resources. Include the Python generated namespace modules and raw runtime modules in the packed artifact. A consumer test must use an actual packed package and immutable Git Cargo dependencies, not hidden workspace source access.

## Schema field map

Use **`App.Geometry.V1`** and payload family **`tools.geometry/v1`**, retaining the body field map's proposed names. Every field below receives its explicit contiguous `id`; `!` means FlatBuffers `(required)`. These are evolving tables and flat vectors. The current generator rejects fixed structs, fixed arrays and nested vectors; this packet does not relax that restriction.

| Table | Exact fields |
| --- | --- |
| `MeshData` | **0** `positions:[double]!`; **1** `triangles:[uint]!`; **2** `vertex_ids:[ulong]!`; **3** `face_ids:[ulong]!` |
| `MeshTopology` | **0** `vertex_ids:[ulong]!`; **1** `triangles:[uint]!`; **2** `face_ids:[ulong]!` |
| `Point3d` | **0** `values:[double]!` |
| `Matrix4d` | **0** `values:[double]!` |
| `OptionalJointIndex` | **0** `value:uint` |
| `OptionalU64` | **0** `value:ulong` |
| `RigJoint` | **0** `id:string!`; **1** `parent:OptionalJointIndex`; **2** `rest_local:Matrix4d!` |
| `RigData` | **0** `joints:[RigJoint]!`; **1** `inverse_bind:[double]!` |
| `SkinData` | **0** `vertex_offsets:[uint]!`; **1** `joint_indices:[uint]!`; **2** `weights:[double]!` |
| `PoseData` | **0** `local:[double]!`; **1** `morph_weights:[double]!` |
| `SkinSpaceData` | **0** `rig_to_world:Matrix4d!`; **1** `mesh_to_world:Matrix4d!` |
| `MeshProfileRecord` | **0** `position_tolerance:double`; **1** `relative_tolerance:double`; **2** `max_vertices:ulong`; **3** `max_triangles:ulong`; **4** `max_work:ulong` |
| `MeshDiagnostic` | **0** `code:string!`; **1** `target:OptionalU64`; **2** `detail:string!` |
| `MeshValidationRecord` | **0** `finite:Check`; **1** `nondegenerate:Check`; **2** `edge_manifold:Check`; **3** `vertex_manifold:Check`; **4** `oriented:Check`; **5** `self_intersection_free:Check`; **6** `components:ulong`; **7** `boundary_edges:[ulong]!`; **8** `diagnostics:[MeshDiagnostic]!` |

`Check:ubyte` is exactly `NotChecked=0, Pass=1, Fail=2`; never cast the Rust enum discriminant, whose order differs. The optional integer tables distinguish absent from present zero; do not use sentinel joint indices or stringify native integers inside these records. An `OptionalU64` table's presence carries value presence even when its scalar default is zero.

Five root wrapper tables each contain **0** `data:<matching table>!`:

| Root selector | Data | Payload registration |
| --- | --- | --- |
| `MeshArtifact` | `MeshData` | `tools.geometry/v1`, `geometry.mesh/v1` |
| `TopologyArtifact` | `MeshTopology` | `tools.geometry/v1`, `geometry.topology/v1` |
| `RigArtifact` | `RigData` | `tools.geometry/v1`, `geometry.rig/v1` |
| `SkinArtifact` | `SkinData` | `tools.geometry/v1`, `geometry.skin/v1` |
| `PoseArtifact` | `PoseData` | `tools.geometry/v1`, `geometry.pose/v1` |

Declare `root_type MeshArtifact; file_identifier "TGM1";`. The other roots are explicitly selected by their complete payload tuple and have no invented file identifier. Generated identifier metadata must say exactly that; do not infer the selected root from four bytes. If later roots need distinct file identifiers, make that a deliberate schema/bundle refinement instead of hand-editing generated metadata. All five registrations pin this bundle's exact BFBS digest and fully qualified `input_type`; the codec selector remains the short root name.

The first packet carries a pose's morph weights because the existing `Pose` type does. It does not claim to transport morph delta sets: no body operation in this slice consumes external morph arrays. `evaluate_skin` morph-before-skin tests below use an explicitly supplied original synthetic delta fixture outside the artifact. A future complete morph library needs an additional shared `MorphTargetData`/`MorphSetData` payload, its vertex correspondence and digest binding. Likewise normals/tangents and their conversion are a stated body Task 7 gap, not filled by `positions`.

### Metadata-only artifact reference

Add a separate schema/bundle **`ToolsFrontend.Artifacts.V1`** so the existing runtime artifact BFBS is not rewritten. Include `schemas/runtime/artifacts.fbs`, retaining its existing generated namespace implementation as an external dependency. New root `ArtifactPayloadReference` has exactly:

| ID | Field |
| --- | --- |
| 0 | `artifact:ToolsFrontend.Runtime.V1.ArtifactDescriptor!` |
| 1 | `catalog_revision:string!` |
| 2 | `kind:string!` |
| 3 | `descriptor_sha256:string!` |
| 4 | `root:string!` |

Use `root_type ArtifactPayloadReference; file_identifier "TFP1";`, and payload registration `tools.artifact-payloads/v1`, `artifact.payload-reference/v1`. Existing `ArtifactDescriptor` fields remain **0** key, **1** blob, **2** original_name, **3** declared_media_type, **4** verified_media_type, **5** producer_attempt, **6** ordered sources, **7** kind, **8** descriptor, **9** partial. Its `RevisionPin` and `BlobRef` remain the shared authority types; there is no duplicate descriptor table in geometry or Atelier.

This root contains metadata only, never payload bytes. The complete tuple resolves a trusted retained reader before bytes are examined. `artifact.blob` supplies the separate exact serialized byte digest/count. An optional descriptor kind/digest, when emitted by a typed producer, must agree with the outer tuple; absence does not authorize guessing. `input_type` is generated registration metadata and must not be passed as the short `root` argument.

## Generator changes and registration rules

Add schema attributes `payload_catalog` and `payload_kind`; annotate only the six payload roots above. They do not use `action_kind` or add commands to `metadata.catalog`. Keep worker `runtime_catalog` registrations unchanged.

Extend `generate_bundle(..., payload_namespaces=())` and its staged internal helper with a backward-compatible optional argument. When explicitly supplied, register payload roots only from those owned namespaces. Included external tables remain available for nested verification, but do not acquire a new payload binding to the importing bundle's digest. Reject incomplete attribute pairs, duplicate owned `(catalog,kind)` bindings, malformed/nonempty identifiers, and a table annotated simultaneously as an action and a payload. Passing no new argument and no payload annotations produces the previous metadata/catalog/generated bytes exactly; test that against current and retained fixture bundles.

For an opted-in bundle, add `metadata.payload_catalog`, keyed by `catalog_revision + "|" + kind`, with values containing `catalog_revision`, `kind`, `descriptor_sha256`, short `root`, fully qualified `input_type`. Emit sorted `payloads.json` with those exact records. Generate the TS/Python/Rust registration constants from the same BFBS metadata. Do not obtain payload bindings by copying a runtime registration list and editing strings. Capture the generated metadata and binary verifier policy together when retaining a new release.

Continue using the existing `external_namespaces` mechanism for TypeScript exports and dependency identifiers, and extend it to resolve **per-table foreign imports**. Today it only changes barrel exports and identifier metadata; flatc's relative imports inside `ArtifactPayloadReference` still need rewriting to the declared published runtime export for `ArtifactDescriptor` and its object type. Derive these rewrites from the supplied namespace mapping and generated imports, not an Atelier-specific path rule; reject an unresolved foreign import during staging. Extend tests to import and build the actual dependent table, proving its qualified type uses the shared generated binding without duplicate classes or short-name collisions. Rust/Python include generation must resolve the same retained namespace modules; generation must fail clearly if a required external namespace cannot be resolved. Retain the current rejection of colliding short object names. Descriptor hashes belong to exact bundles: an imported table's layout appears in the importing BFBS, while a standalone artifact registration still names the bundle that owns that root.

Generate field-ID constants from the reflected IDs for opted-in bundles only, including optional vector fields in an original small fixture. Keep old opt-out file inventories unchanged. The constants are needed by shared presence helpers because flatc's TS object `unpack()` collapses an absent vector into an empty array. Optional provider bone reference vectors later require absent versus explicitly empty to remain distinct. Do not compensate with hardcoded Atelier field numbers or a JSON roundtrip.

The generator keeps atomic staging/refusal behavior. A malformed new schema or unresolved include must leave every previously usable output unchanged. Run generation twice from clean staged directories and compare all generated files, including LF normalization, payload metadata and BFBS hashes.

## Additive raw verifier API

Use the same exact name across the new public methods, with language naming conventions:

```rust
impl Codec<'_> {
    pub fn verify_root(&self, root: &str, bytes: &[u8]) -> Result<(), String>;
    pub fn verify_root_with_budget(
        &self, root: &str, bytes: &[u8], limits: &DecodeLimits,
        budget: &mut DecodeBudget, initial_depth: usize,
    ) -> Result<(), String>;
}

pub type VerifyRootFn = fn(
    &str, &[u8], &DecodeLimits, &mut DecodeBudget, usize,
) -> Result<(), String>;
pub struct RegisteredRawCodec<'a> {
    pub metadata: &'a serde_json::Value,
    pub verify_root: VerifyRootFn,
}
pub struct PayloadBinding {
    pub catalog_revision: String, pub kind: String,
    pub descriptor_sha256: String, pub root: String,
}
pub struct RawPayloadDispatch<'a> { /* private, immutable entries */ }
impl<'a> RawPayloadDispatch<'a> {
    pub fn new(codecs: &[RegisteredRawCodec<'a>]) -> Result<Self, String>;
    pub fn verify_with_budget(
        &self, binding: &PayloadBinding, bytes: &[u8], limits: &DecodeLimits,
        budget: &mut DecodeBudget, initial_depth: usize,
    ) -> Result<(), String>;
}
```

`new` validates each generated registration against its supplied metadata objects, qualified namespace and descriptor. Reject duplicate exact registrations and conflicting reuse of a catalog/kind; retained generations use distinct catalog revisions. Store a selected immutable raw verifier function per registration. Selection compares all four caller fields before invoking it; no latest-reader fallback, common-catalog shortcut or JSON projection. New raw registrations are not operation capabilities. Do not add fields to the existing `RegisteredCodec`, route artifacts through `RuntimeCodec::register_payload`, or retrofit raw policy onto immutable codec/v2.

TypeScript `createCodec` adds `verifyRoot` and `verifyRootWithBudget`; Python `Codec` adds `verify_root` and `verify_root_with_budget`. Add parallel `RegisteredRawCodec`/`RawPayloadDispatch` (Python snake_case methods), keeping common tuple names. Exact typed registration records come from generated metadata, not JSON request values. Raw verification accepts no application callbacks during byte traversal and does not construct the projected table graph.

The existing Rust private preflight is a useful base, but exporting it alone is insufficient: it currently does not check root file identifiers or enum membership. The new method must check the selected root identifier from metadata, enforce reflected enum membership for present/default scalar fields and vector elements, validate initial depth and cumulative budget at entry, then perform bounded descriptor traversal. Preserve every existing decode method's behavior and archived verifier closure. A private strict-verification mode/helper is acceptable; no public option disables required checks.

Keep limits at or below **16 MiB actual bytes, depth 64, 100,000 tables, 64 MiB apparent bytes, 1,000,000 elements per vector**, and existing bounded UTF-8 string/detail limits. Expose optional `maxTables`/`maxApparentBytes` tightening in current TS limits and Python equivalents so all three raw verifiers can run the same exact cumulative-budget fixtures. Rust uses its existing `DecodeLimits` fields. Reject invalid negative/fractional/overflowing JS/Python budgets, Python bool-as-int, depth outside range, and a supplied already-exhausted budget before traversal. Charge aliases repeatedly by traversal; sharing one small physical vector cannot bypass apparent-size limits. A failure may leave consumed budget charged; never reset a packet's budget to retry another root.

Raw verification checks buffer ranges/alignment/offsets, required-field presence, vector spans, UTF-8 and terminators, canonical bools, finite floats, enums, identifiers and budgets. It does not change `-0`, parse u64 through a float, silently fill a missing vector, or claim bind/fit/collision validity. It can validate bounded UTF-8 without building an object graph; do not claim all languages allocate zero bytes while validating strings.

Add a shared checked `table_field_present(bytes, table_offset, field_id)` helper, exported as `tableFieldPresent` in TS and `table_field_present` in Python. It performs checked vtable/field bounds itself and uses generated field-ID constants. The typed reader uses this helper alongside generated accessors to preserve optional vector/table presence. It does not guess presence from vector length. Rust generated `Option` and Python generated `IsNone` helpers may be used directly where they retain the same distinction.

Verification establishes validity only for the bytes actually traversed. Rust retains an immutable slice during synchronous verification/read. Python high-level readers own `bytes`, copying mutable bytearray/memoryview inputs before verification. Check `nbytes` against the admitted byte cap and reject unsupported/noncontiguous views before allocating that copy; length in elements is not necessarily byte length. TS high-level readers first reject SharedArrayBuffer-backed inputs and `byteLength` outside the admitted byte cap, then copy ordinary input into private owned bytes before verification/read. They do not hand a supposedly immutable verification token around a caller-owned mutable Uint8Array. Read/accessor callbacks must not expose mutable internal bytes; use a synchronous verified read that returns independent values. Low-level `verifyRoot` returning void is a momentary check, not a durable authorization capability.

## Typed binary writing and shared engine conversion

Generated FlatBuffers builders/accessors are the only representation machinery. There is no JSON authority intermediary and no replacement mesh serialization in Atelier. Native u64 values are Rust `u64`, TS `bigint`, Python `int`; JSON decimal strings remain the existing command/summary convention only.

For authoritative binary writes, enable `FlatBufferBuilder::force_defaults(true)`, TS `Builder.forceDefaults(true)`, Python `Builder.ForceDefaults(True)`. Generated scalar table builders otherwise omit `-0` when compared with default `0`, losing its sign. Double vectors preserve their bits directly. Use explicit generated vector/table builders where object APIs collapse presence. Force defaults is the new artifact writer policy; do not change older command canonicalization or frozen encoders globally.

Admit writer input before flattening, cloning, object packing or builder growth: check vector/table/string counts and every length/product/sum with overflow-safe arithmetic, charge a cumulative bounded input traversal, and enforce the same hard structural ceilings. An input whose raw scalar/vector bytes already exceed `max_bytes` is refused before making a copy. Bound intermediate builder/flattening storage by the admitted total data and table overhead, then check actual finished bytes against `max_bytes`; the final check alone is insufficient. The byte cap is an artifact-size cap, not a claim that language object overhead or total process RAM equals16 MiB. Tests must observe that over-cap input is refused before copy/packing callbacks execute.

Provide shared Rust conversion functions, namespaced modules to avoid generated-name conflicts:

```rust
// These return binary/representation errors, not a geometric qualification.
mesh::encode_mesh(&tools_frontend_mesh::Mesh, &DecodeLimits) -> Result<Vec<u8>, String>
mesh::decode_mesh(&[u8], &DecodeLimits, &mut DecodeBudget) -> Result<Mesh, String>
mesh::encode_topology(&Mesh, &DecodeLimits) -> Result<Vec<u8>, String>
rig::encode_rig(&Rig, &DecodeLimits) -> Result<Vec<u8>, String>
rig::decode_rig(&[u8], &DecodeLimits, &mut DecodeBudget) -> Result<Rig, String>
skin::encode_skin(&Skin, &DecodeLimits) -> Result<Vec<u8>, String>
skin::decode_skin(&[u8], &DecodeLimits, &mut DecodeBudget) -> Result<Skin, String>
pose::encode_pose(&Pose, &DecodeLimits) -> Result<Vec<u8>, String>
pose::decode_pose(&[u8], &DecodeLimits, &mut DecodeBudget) -> Result<Pose, String>
```

These entrypoints have fixed generated roots and call the shared verifier before generated access/unpack. External artifact delivery first resolves the full binding tuple; standalone calls do not authorize a Store key or validate the blob digest. Expose equivalent generated bounded read helpers for TS/Python without duplicating the numerical engine. Body nested `MeshData`/`RigData` conversions additionally use checked table conversion helpers after the containing body root has been verified with one cumulative budget; they must not pretend nested tables are independent root buffers or reset the budget per mesh/rig.

For that nested-body use, expose `mesh::{to_data,from_data}`, `rig::{to_data,from_data}`, `skin::{to_data,from_data}`, and `pose::{to_data,from_data}`. Each accepts `(&EngineType, &DecodeLimits)` or `(&GeneratedDataT, &DecodeLimits)` respectively and returns `Result<GeneratedDataT,String>` or `Result<EngineType,String>`. These owned generated object tables have required vectors; their use does not authorize dropping optional presence elsewhere in a body artifact. In `validation`, add `matrix_to_data`/`matrix_from_data` for Mat4/Matrix4dT, `point_to_data`/`point_from_data` for Vec3/Point3dT, `profile_to_data`/`profile_from_data` for MeshProfile/MeshProfileRecordT, and `report_to_data` for MeshValidation/MeshValidationRecordT, with the same argument/result convention. Nested `from_data` conversion admits the already-owned record and counts before allocating engine vectors; the containing root's one raw verification budget remains separate and is not reset or reinterpreted as numerical work. Avoid an inverse diagnostic conversion that would need to invent `'static` strings.

Representation admission is exact: positions=3×vertex IDs, triangles=3×face IDs; all checked lengths before multiplication/indexing; one unique stable ID per vertex/face; in-range triangle indices; Point3d length3; matrix length16; inverse-bind length16×joint_count; nonempty unique joint IDs; optional parent indices in range; acyclic parent graph with arbitrary input order; skin offsets nonempty/first0/nondecreasing/final=both influence vector lengths; no duplicate joint entry within a vertex; pose locals a multiple of16. Check all u64→usize/u32 and vector-count conversions, with explicit errors rather than truncation. Preserve unused vertices, array/winding order, all influence entries including exact zero, and optional presence. A zero-vertex skin uses offsets `[0]`; an empty or nonunit influence list for an existing vertex is not repaired.

Rig-parent traversal here validates graph representation only; no matrix inversion, joint frames or world transforms are reimplemented in the wire crate. Finite 16-entry matrices are transportable, but affine/invertibility/bind coherence and pose/rig/mesh correspondence are numerical admission supplied by the existing shared skin kernel. Likewise the kernel owns exact `[0,1]`, complete-weight and 32-Float64-epsilon sum policy. Decoding a report or an invalid-but-representable candidate does not turn those checks into Pass. Any service capability requiring valid bind/skin must have actual numerical evidence from that kernel. Do not introduce a second slightly different unit-weight solver into TS/Python or a wire adapter.

The schema uses column-major matrices acting on column vectors. `rest_local` is relative to its parent or rig space; `Pose.local` is an absolute local replacement, not a delta. Inverse bind maps original mesh-local bind positions into joint bind-local positions, including any nonidentity mesh bind placement. Evaluation remains `inverse(mesh_to_world) * rig_to_world * joint_global * inverse_bind`. Translation and positions use one caller-declared length unit; geometry records do not invent metres. Body headers supply actual normalized metres and provider provenance.

`MeshValidationRecord` faithfully transports the supplied report. `MeshDiagnostic.code` is an owned wire string; the numerical engine's `MeshError.code` is `&'static str`. Do not leak arbitrary decoded strings to manufacture `'static` engine errors or make schema code tables accidentally exhaustiveness-limited. Keep decoded diagnostics as generated/owned report data unless an explicit known-code conversion is needed. Validate enum meaning and edge-pair count, but do not trust a transported Pass as a recomputed geometric qualification.

Deterministic hashes are hashes of the original serialized bytes. The shared authoritative writer has a versioned deterministic construction order and force-defaults policy, tested with repeated writes. Do not require Rust/TS/Python builders to produce identical table/vtable layout unless a fixture proves that deliberately; they must read one another's data with identical Float64/u64/presence meaning. A foreign valid buffer retains its original digest, not the digest of a local re-encoding. Geometry byte hash, topology byte hash, provider topology key, body binding/pose identity and Store revision stay distinct.

## Tasks and decisive fixtures

### Task 1 — bounded raw verification and immutable registration

1. Write new raw tests before implementation in common Rust/TS/Python test suites. A fixture table has a finite double scalar and vector, exact u64 scalar/vector, enum, bool, required vector and optional vector; encode it with generated builders, not JSON projection. Initial tests must expose the missing raw method/identifier/enum/presence support.
2. Implement the additive methods/helper and new raw dispatcher. Preserve existing Codec fields and every frozen release file. Registration tests mutate each tuple field independently and require rejection before accessor callbacks; another root with a compatible shape must not be selected implicitly. Historical dispatch uses its retained raw verifier policy even after a new release is installed.
3. Prove one budget spans two independent roots and nested aliases: choose each individually valid but combined one-over table/apparent limits. Test exactly-at and one-less limits, default-root identifier omission/corruption, invalid enums including vectors, absent required fields, malformed vtable/table/offset/stride, invalid UTF-8, bool2, NaN/±infinity and truncated scalar/vector. Catch exceptions/results; no panic, unbounded allocation, overflow or infinite loop.
4. Run current/frozen common contracts and runtime worker conformance. Assert original common/worker descriptor hashes and retained codec source hashes unchanged. Freeze new API and report actual test commands before Task 2 consumes it.

### Task 2 — schema-derived metadata and portable generic reference

1. Add original generator fixtures for owned payload attributes, external includes, duplicate/action collisions and optional vector presence. Negative generation leaves existing outputs unchanged. Old opt-out generation must remain byte-for-byte identical.
2. Implement payload metadata and field-ID generation, then the separate artifact-reference schema/package. Confirm runtime artifact schema/BFBS and existing worker files remain unchanged.
3. Round-trip complete descriptor fields and ordered pins, absent optional fields versus empty vector/string where permitted, u64 byte count above2^53 and exact tuple references. No payload bytes appear in the reference; an optional opaque descriptor string does not override the tuple. Freeze reference namespace/field IDs before body schemas import it.

### Task 3 — geometry fields, exact binary readers and writer policy

1. Add the exact tables/five roots, generated metadata and safe reader helpers. Cross-language fixture doubles are represented in the test oracle as hexadecimal u64 bit patterns: `0000000000000000`, `8000000000000000`, `0000000000000001`, `8000000000000001`, `0010000000000000`, `3ff0000000000000`, `3ff0000000000001`, `bff0000000000001`, `7fefffffffffffff`. No JSON numeric literal is the bit oracle.
2. Put those patterns in vectors and standalone scalar fields; include `MeshProfileRecord` in a fixture root so scalar default omission is tested. Directly compare Rust `to_bits`, TS DataView `getBigUint64`, Python `struct.pack/unpack`, and original buffer SHA before/after read. Demonstrate the default-off `-0` regression first, then require force-defaults writes to preserve it. The largest finite values are transport fixtures, not a claim they pass geometric extent arithmetic.
3. Use IDs0,2^53+1,u64::MAX; preserve parent None versus Some(0); required empty vectors versus absent invalid vectors; optional absent versus empty vectors in the presence fixture. Check nonempty byteOffset TS subarrays and reject shared-memory mutation hazards. No 64-bit ID enters JavaScript Number.
4. Create malformed positions/triangles/matrix/inverse-bind/CSR cases, duplicate IDs, out-of-range indices, parent cycles/self-parent, unknown enum and excessive counts before allocation. Use a16-influence single vertex fixture, deliberately unsorted influences and zero entries, proving no top-N cap or implicit sorting/normalization. Representable nonunit/invalid-bind inputs must remain numerically unqualified and fail the actual kernel when evaluated.
5. Record measured actual byte/table/apparent counts for an original provider-sized fixture:19,158 source points,13,380 surface vertices,26,756 triangles,163 joints,40,156 surface influences, full u64 identities. It must fit declared limits without disabling any limit; if the later body artifact exceeds its cap, refine that artifact structure explicitly rather than globally raising limits.

### Task 4 — shared engine adapters and evaluation parity

1. Implement the pure conversions after the schema/raw APIs freeze. Test readonly source equality down to all f64 bits and complete ordered IDs/influences. Conversion does not alter `max_work` or claim wire traversal is numerical engine work.
2. Use an original two-joint analytic fixture with arbitrary joint array order, nonidentity mesh-node bind placement and rig-to-world placement, mirrored/reflected affine placement, complete weights, and one explicit full morph delta array. Serialize/decode rig/skin/pose/mesh, evaluate the actual shared `evaluate_skin_in_space_counted`, and compare against the existing independent scalar oracle. Morph deltas are explicit test inputs, not claimed to reside in a nonexistent morph payload.
3. Prove morph-before-skin, absolute local replacement, bind identity displacement, and source immutability survive the boundary. Keep full kernel diagnostics for incomplete weights, zero/partial weights, singular bind, cycles and work exhaustion. The wire tests do not replace the numerical suite or claim that a degenerate posed blend is collision-free.
4. Atelier later owns the real provider artifact roundtrip (all163 bones and full conversion report). This shared packet can exercise original equivalent-size fixtures and existing published math without pulling MakeHuman/provider semantics into the library.

### Task 5 — release, packaging and independent review

1. Regenerate from clean staging twice; compare schema, BFBS, field-ID metadata, readers and fixture hashes. Run `cargo test -p tools-frontend-contracts`, both new contract crate suites, existing mesh tests impacted by adapter use, targeted TS tests, Python conformance, strict scoped Clippy, `npm run typecheck`, `npm run build`, and the existing runtime/retained conformance gates. Record exact commands in the report; do not claim tests ran while writing this plan.
2. Run an isolated packed npm consumer and Python consumer using exported resources only, plus an immutable Git Cargo consumer after publication. Decode the same generated binary fixtures across all three languages and compare bit manifests and original byte hashes. A bundle that only works because the shared repository is on PYTHONPATH is not packaged success.
3. Independent review checks raw traversal/presence/immutability, exact tuple resolution, resource budgets, default emission, CSR and matrix ordering, generated versus retained namespace ownership, and no old release changes. Review the new verifier closure before freezing it as the first artifact reader policy release, proposed `raw-codec/v1` under `schemas/releases/raw-codec-v1/manifest.json`, with captured Rust `releases/raw_v1/` and TS/Python `releases/raw_v1` modules. Use the existing release-capture/hash discipline; include the full bounds/enum/identifier/presence policy and any conversion of the stable public budget arguments into captured internal types. Freeze the corresponding geometry/reference schema, registrations, generated readers, optional-presence adapters and writer policy with their payload releases. Retained Python imports must resolve captured namespace modules without modifying global `sys.modules` or finding mutable latest generated modules. Do not merely rename a mutable current Codec to a retained release.
4. Freeze exact new schema/BFBS/generated/runtime/builder-policy hashes, publish S, then let root repin A's real Cargo/npm consumers. Only then may the body contract owner import shared records. Store descriptor reads and synchronous source-artifact atomicity remain additional body Gate1 prerequisites, covered by their own plans and review.

## Acceptance and exclusions

Completion means an independently reviewed, published binary contract and packaged reader/writer boundary with exact-bit, identity, presence and malformed-input evidence. It does not advertise a new mutation, body capability, upload endpoint, rendering feature, provider import, animation path or completed BODY-01. The next body packet must bind these records to exact provider/profile/policy/source/bind/pose provenance and immutable Store artifacts using the approved source-publication transaction.

This document intentionally leaves new descriptor digests unassigned until deterministic generation. It assigns precise fields/APIs/files and acceptance tests, rather than claiming unpublished resources or tests already exist.
