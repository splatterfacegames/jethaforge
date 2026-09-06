# Shared FlatBuffers contracts

The public JavaScript import is `@jethac/tools-frontend-stack/contracts`; the Rust crate is `tools-frontend-contracts`. Neither depends on React, a host, a garment model or an application service.

`schemas/common/control.fbs` owns `ResourceRef`, `OperationRequest`, `OperationReceipt`, `Problem`, `FieldError`, `ChangeEvent`, `ArtifactRef` and `Frame`, plus the status enum. Generated Rust, TypeScript and Python accessor/object APIs accompany the `.bfbs` descriptor. Common control and bulk traffic use the same binary system.

`commonCodec.encodeJson(root, value)` / `decodeJson(root, bytes)` and Rust `common_codec()` handle common records directly. An application registers its own exact payload roots by invoking `createCodec(metadata)` or Rust `Codec { metadata, encode_raw, decode_raw }` with generated descriptor metadata and binding functions. Nested action buffers are selected by the pinned `(catalog_revision, kind)` registration; the shared schema has no cross-application domain union.

The reusable `scripts/contracts/generator.py::generate_bundle` generates bindings, reflection metadata, Rust binding functions, JSON Schema and catalog projections. `python scripts/contracts/generate.py` regenerates this library independently. Consumers call the same generator with their `.fbs` path and output directories. `external_namespaces` maps included common records to a published package export and the common descriptor, so consumers keep app-specific types in their own repository.

JSON integer64s are canonical decimal strings; physical numbers must be finite; annotated numeric tables flatten without losing required presence. Bounded binary readers reject malformed offsets, invalid required fields, unknown enums and excessive size/depth before application dispatch. TS uses descriptor-driven construction to preserve absent vectors, because the upstream TS object API unconditionally emits vector defaults.

Toolchain pins are in `scripts/contracts/bootstrap.py` and `requirements.txt`, with checksum-verified compiler download. Common generated outputs have independent Rust and TS tests. Atelier additionally exercises an eight-fixture, three-language encode/read matrix through this shared runtime, including a bulk frame at maximum uint64 and a revision-bound source snapshot.

Schema-evolution tests cover deprecated fields, nullable scalar presence, exact defaults above JavaScript's safe-integer range and empty-vector alignment. The generator supports evolving tables; fixed structs, unions and colliding short root names are explicitly rejected. A pinned-compiler defect loses some unsigned64 defaults in BFBS; generated-binding consistency checks refuse those schemas before publishing any files. Generation stages and verifies the complete bundle before replacing prior outputs.

The current common bundle covers foundation control and bulk records. Query/job/session discovery and transport/client policies are additional registered framework modules; these records alone do not implement authentication, receipt retention, durable operations, frame scheduling or a solver.
