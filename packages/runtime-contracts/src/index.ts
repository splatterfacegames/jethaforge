import { createCodec } from '../../contracts/src/projection';
import { metadata } from './generated/metadata';
export * from './generated/bindings';
export { metadata as runtimeMetadata };

export interface PayloadRegistration { catalog_revision: string; kind: string; descriptor_sha256: string; root: string; correlation?: string | null }
export interface PayloadCodec { readonly metadata?: any; encodeJson(root: string, value: unknown): Uint8Array; decodeJson(root: string, bytes: Uint8Array): any }
const MAX_BYTES = 1048576;
const fail = (code: string): never => { throw new Error(code); };
const decimal = (v: unknown) => typeof v === 'string' && /^(0|[1-9][0-9]*)$/.test(v) && BigInt(v) <= 18446744073709551615n;
const positive = (v: unknown) => decimal(v) && v !== '0';
const flat = (v: unknown) => typeof v === 'string' && /^[A-Za-z0-9][A-Za-z0-9._-]{0,254}$/.test(v) && v !== '.' && v !== '..';
const identity = (v: unknown) => typeof v === 'string' && v.length > 0 && new TextEncoder().encode(v).length <= 255 && !/[\u0000-\u001f\u007f-\u009f]/.test(v);
const key = (r: PayloadRegistration) => JSON.stringify([r.catalog_revision, r.kind, r.descriptor_sha256, r.root]);

/** Runtime semantic policy around the shared descriptor verifier; no process state lives here. */
export function createRuntimeCodec() {
 const limits = { maxBytes: MAX_BYTES, maxDepth: 32, maxStringBytes: 1024, stringLimits: { message: 4096, detail: 4096 } };
 const raw = createCodec(metadata, limits);
 const freshBudget = () => ({ tables: 0, apparentBytes: 0, semanticTables: 0 });
 const registrations = metadata.runtime_catalog as Record<string, PayloadRegistration>;
 const external = new Map<string, { handler: PayloadCodec; verifier: ReturnType<typeof createCodec> }>();
 const validate = (root: string, value: any, depth = 0, budget = freshBudget()): void => {
  if (depth >= 32 || ++budget.semanticTables > 100000) fail('WORKER_PROTOCOL_LIMIT');
  const def = (metadata.objects as any)[root] ?? fail('SCHEMA_INCOMPATIBLE');
  for (const field of def.fields) {
   const v = value[field.name]; if (v === undefined || v === null) continue;
   if (field.type.base_type === 'String') {
    if (new TextEncoder().encode(v).length > (['message', 'detail'].includes(field.name) ? 4096 : 1024)) fail('WORKER_PROTOCOL_LIMIT');
    if ((field.name.endsWith('sha256') || ['input_descriptor', 'result_descriptor', 'payload_descriptor'].includes(field.name)) && !/^[0-9a-f]{64}$/.test(v)) fail('INVALID_DIGEST');
   }
   if (field.type.base_type === 'Obj') validate(field.type.object, v, depth + 1, budget);
   if (field.type.base_type === 'Vector' && field.type.element === 'Obj') for (const item of v) validate(field.type.object, item, depth + 1, budget);
  }
  if (root === 'BoundPayload') {
   if (value.bytes.length > MAX_BYTES) fail('WORKER_PROTOCOL_LIMIT');
   const builtin = registrations[value.root];
   if (builtin && key(builtin) === key(value)) {
    const nested = raw.decodeJson(value.root, Uint8Array.from(value.bytes), true, budget, depth + 1); validate(value.root, nested, depth + 1, budget);
   } else {
    const selected = external.get(key(value)) ?? fail('SCHEMA_INCOMPATIBLE');
    selected.verifier.decodeJson(value.root, Uint8Array.from(value.bytes), true, budget, depth + 1);
    selected.handler.decodeJson(value.root, Uint8Array.from(value.bytes));
   }
  }
  if (root === 'WorkerFrame') {
   if (value.protocol_version !== 1 || !identity(value.session_id) || !positive(value.sequence)) fail('WORKER_FRAME_INVALID');
   const r = Object.values(registrations).find(r => r.catalog_revision === value.payload_catalog_revision && r.kind === value.kind && r.descriptor_sha256 === value.payload_descriptor && r.correlation) ?? fail('SCHEMA_INCOMPATIBLE');
   const request = value.request_id !== undefined, reply = value.reply_to !== undefined;
   if ((r.correlation === 'request' && (!request || reply)) || (r.correlation === 'reply' && (!reply || request)) || (r.correlation === 'event' && (request || reply))) fail('WORKER_CORRELATION_INVALID');
   if ((request && !identity(value.request_id)) || (reply && !identity(value.reply_to))) fail('WORKER_CORRELATION_INVALID');
   const nested = raw.decodeJson(r.root, Uint8Array.from(value.payload), true, budget, depth + 1); validate(r.root, nested, depth + 1, budget);
   if (r.root === 'WorkerStart' && nested.request_id !== value.request_id) fail('WORKER_CORRELATION_INVALID');
  }
  if (root === 'AttemptFence' || root === 'WorkerStart') {
   if (!positive(value.generation) || !decimal(value.controller_epoch) || !['namespace', 'launch_id', 'attempt_id', 'job_id'].every(k => identity(value[k]))) fail('ATTEMPT_BINDING_INVALID');
  }
  if (root.startsWith('Worker') && ((root === 'WorkerStart' && !positive(value.controller_epoch)) || (value.fence && !positive(value.fence.controller_epoch)))) fail('ATTEMPT_BINDING_INVALID');
  if (root === 'WorkerStart') {
   const p = value.parameters, e = value.executor;
   if (p.descriptor_sha256 !== e.input_descriptor || p.catalog_revision !== e.catalog_revision || p.kind !== e.kind) fail('EXECUTOR_BINDING_INVALID');
   if (new Set(value.input_tokens.map((v: any) => v.artifact_id)).size !== value.input_tokens.length) fail('INPUT_TOKEN_INVALID');
  }
  if (root === 'WorkerInputToken' || root === 'WorkerOutputToken') { if (!flat(value.token)) fail('WORKER_TOKEN_INVALID'); }
  if (root === 'WorkerProgress' || root === 'JobProgress') {
   if (value.fraction !== undefined && (!Number.isFinite(value.fraction) || value.fraction < 0 || value.fraction > 1)) fail('PROGRESS_INVALID');
   if (value.completed !== undefined && value.total !== undefined && BigInt(value.completed) > BigInt(value.total)) fail('PROGRESS_INVALID');
  }
  if (root === 'JobBudget' && (['wall_time_ms', 'process_memory_bytes', 'scratch_bytes', 'output_bytes'].some(k => !positive(value[k])) || !value.output_count || !value.max_processes)) fail('JOB_BUDGET_INVALID');
  if (root === 'WorkerNegotiatedLimits' && (value.frame_bytes < 8 || value.frame_bytes > MAX_BYTES || !value.chunk_bytes || value.chunk_bytes > 4194304 || !value.queue_frames || value.queue_frames > 8 || !positive(value.heartbeat_interval_ms) || !positive(value.heartbeat_timeout_ms))) fail('WORKER_LIMITS_INVALID');
  if (root === 'WorkerReady' && value.selected_version !== 1) fail('PROTOCOL_INCOMPATIBLE');
  if (root === 'WorkerHello' && (!value.versions.includes(1) || new Set(value.versions).size !== value.versions.length)) fail('PROTOCOL_INCOMPATIBLE');
  if (root === 'RuntimeEvent' && value.stream !== 'tools.runtime/v1') fail('RUNTIME_CURSOR_STREAM_INVALID');
  if ((root === 'JobView' || root === 'AttemptView') && ((value.observation === 5) !== (value.outcome !== undefined))) fail('JOB_OUTCOME_INVALID');
 };
 const codec = {
  metadata,
  encodeJson(root: string, value: unknown): Uint8Array { const bytes = raw.encodeJson(root, value); codec.decodeJson(root, bytes); return bytes; },
  decodeJson(root: string, bytes: Uint8Array): any { const budget = freshBudget(); const value = raw.decodeJson(root, bytes, true, budget); validate(root, value, 0, budget); return value; },
  catalog(): PayloadRegistration[] { return Object.values(registrations).map(r => ({ ...r })); },
  registerPayload(r: PayloadRegistration, handler: PayloadCodec, descriptorMetadata = handler.metadata): void {
   if (!/^[0-9a-f]{64}$/.test(r.descriptor_sha256) || !r.root || !r.kind || !r.catalog_revision || external.has(key(r)) || (registrations[r.root] && key(registrations[r.root]) === key(r))) fail('PAYLOAD_REGISTRATION_INVALID');
   if (descriptorMetadata?.descriptor_sha256 !== r.descriptor_sha256 || !descriptorMetadata?.objects?.[r.root]) fail('PAYLOAD_METADATA_REQUIRED');
   external.set(key(r), { handler, verifier: createCodec(descriptorMetadata, { ...limits, maxStringBytes: MAX_BYTES, stringLimits: {} }) });
  },
  payload(root: string, value: unknown): any { const r = registrations[root] ?? fail('SCHEMA_INCOMPATIBLE'); return { catalog_revision: r.catalog_revision, kind: r.kind, descriptor_sha256: r.descriptor_sha256, root, bytes: Array.from(codec.encodeJson(root, value)) }; },
  frame(root: string, value: unknown, sessionId: string, sequence: string, correlation: { request_id?: string; reply_to?: string } = {}): any {
   const r = registrations[root] ?? fail('SCHEMA_INCOMPATIBLE');
   const result = { protocol_version: 1, session_id: sessionId, sequence, kind: r.kind, payload_catalog_revision: r.catalog_revision, payload_descriptor: r.descriptor_sha256, payload: Array.from(codec.encodeJson(root, value)), ...correlation };
   validate('WorkerFrame', result); return result;
  },
  validateReady(hello: any, ready: any): void {
   validate('WorkerHello', raw.decodeJson('WorkerHello', raw.encodeJson('WorkerHello', hello)));
   validate('WorkerReady', raw.decodeJson('WorkerReady', raw.encodeJson('WorkerReady', ready)));
   if (hello.host_nonce !== ready.host_nonce || !hello.versions.includes(ready.selected_version) || Object.keys(hello.executor).some(k => hello.executor[k] !== ready.executor[k]) || ready.capabilities.some((c: string) => !hello.capabilities.includes(c))) fail('WORKER_CAPABILITY_MISMATCH');
   for (const k of ['frame_bytes', 'chunk_bytes', 'queue_frames']) if (ready.limits[k] > hello.limits[k]) fail('WORKER_CAPABILITY_MISMATCH');
   for (const k of ['heartbeat_interval_ms', 'heartbeat_timeout_ms']) if (ready.limits[k] !== hello.limits[k]) fail('WORKER_CAPABILITY_MISMATCH');
  },
 };
 return codec;
}
export const runtimeCodec = createRuntimeCodec();
