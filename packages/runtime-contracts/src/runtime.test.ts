import { describe, expect, it } from 'vitest';
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { createRuntimeCodec, runtimeCodec, runtimeMetadata } from './index';
import { createCodec } from '../../contracts/src/projection';
import { metadata as retainedV1 } from './retained-fixtures/v1/metadata';
import { metadata as retainedV2 } from './retained-fixtures/v2/metadata';
const fixtures = JSON.parse(readFileSync(process.env.RUNTIME_FIXTURES_PATH ?? 'schemas/runtime/tests/fixtures.json', 'utf8'));
describe('generated runtime contracts', () => {
 it('rejects malformed wire scalars and aggregate nested alias budgets before expansion', () => {
  const directory = process.env.RUNTIME_INVALID_DIR ?? 'schemas/runtime/tests/generated/invalid';
  for (const attack of JSON.parse(readFileSync(join(directory, 'manifest.json'), 'utf8'))) {
   const codec = createRuntimeCodec();
   if (attack.external_registration) codec.registerPayload(attack.external_registration, createCodec(runtimeMetadata));
   expect(() => codec.decodeJson(attack.root, new Uint8Array(readFileSync(join(directory, attack.file)))), attack.name).toThrow(attack.name.includes('alias_budget') ? /Apparent/ : undefined);
  }
 }, 30000);
 it('preserves exact u64 and absent progress', () => {
  for (const generation of ['9007199254740993', '18446744073709551615']) {
   const encoded = runtimeCodec.encodeJson('WorkerStart', { ...fixtures.WorkerStart, generation });
   const decoded = runtimeCodec.decodeJson('WorkerStart', encoded);
   expect(decoded.generation).toBe(generation); expect(decoded).not.toHaveProperty('progress');
  }
 });
 it('rejects mismatched descriptor/correlation/sequence before dispatch', () => {
  const frame = runtimeCodec.frame('WorkerStart', fixtures.WorkerStart, 'session-1', '1', { request_id: 'start-1' });
  for (const change of [{ reply_to: 'other' }, { payload_descriptor: '0'.repeat(64) }, { sequence: '0' }]) expect(() => runtimeCodec.encodeJson('WorkerFrame', { ...frame, ...change })).toThrow();
  expect(() => runtimeCodec.decodeJson('WorkerFrame', new Uint8Array(8))).toThrow();
 });
 it('preserves zero progress and rejects capabilities absent from trusted hello', () => {
  const value = runtimeCodec.decodeJson('WorkerProgress', runtimeCodec.encodeJson('WorkerProgress', fixtures.WorkerProgress));
  expect(value.completed).toBe('0'); expect(value.fraction).toBe(0);
  runtimeCodec.validateReady(fixtures.WorkerHello, fixtures.WorkerReady);
  expect(() => runtimeCodec.validateReady(fixtures.WorkerHello, { ...fixtures.WorkerReady, capabilities: ['unregistered'] })).toThrow();
 });
 it('freshly roundtrips every fixture', () => {
  expect(Object.keys(fixtures).sort()).toEqual(runtimeCodec.catalog().map(r => r.root).sort());
  for (const [root, fixture] of Object.entries(fixtures)) {
   const bytes = runtimeCodec.encodeJson(root, fixture);
   expect(runtimeCodec.encodeJson(root, runtimeCodec.decodeJson(root, bytes))).toEqual(bytes);
  }
 });
 it('rejects noncanonical integers, forged nested bindings and bounded malformed input', () => {
  for (const generation of ['01', '-1', '18446744073709551616', 9007199254740993]) expect(() => runtimeCodec.encodeJson('WorkerStart', { ...fixtures.WorkerStart, generation })).toThrow();
  expect(() => runtimeCodec.encodeJson('WorkerStart', { ...fixtures.WorkerStart, parameters: { ...fixtures.WorkerStart.parameters, descriptor_sha256: 'f'.repeat(64) } })).toThrow();
  expect(() => runtimeCodec.decodeJson('WorkerFrame', new Uint8Array(1048577))).toThrow();
 });
 it('retains the original binding after additive schema registration', () => {
  const codec = createRuntimeCodec(); const bindings: any[] = [];
  for (const [version, metadata] of [['v1', retainedV1], ['v2', retainedV2]] as const) {
   const raw = createCodec(metadata);
   const registration = { catalog_revision: `fixture.runtime/${version}`, kind: 'fixture.payload/v1', descriptor_sha256: metadata.descriptor_sha256, root: 'RetainedRuntimePayload' };
   codec.registerPayload(registration, raw);
   const value = { value: '18446744073709551615', ...(version === 'v2' ? { note: 'x'.repeat(2048) } : {}) };
   bindings.push({ ...registration, bytes: Array.from(raw.encodeJson(registration.root, value)) });
  }
  for (const binding of bindings) expect(codec.decodeJson('BoundPayload', codec.encodeJson('BoundPayload', binding))).toEqual(binding);
  expect(() => codec.encodeJson('BoundPayload', { ...bindings[0], descriptor_sha256: '0'.repeat(64) })).toThrow();
 });
 it.runIf(!!process.env.RUNTIME_MATRIX_DIR)('freshly emits TypeScript and verifies Python/Rust buffers', () => {
  const directory = process.env.RUNTIME_MATRIX_DIR!;
  mkdirSync(join(directory, 'typescript'), { recursive: true });
  for (const [root, value] of Object.entries(fixtures)) {
   const own = runtimeCodec.encodeJson(root, value);
   writeFileSync(join(directory, 'typescript', `${root}.bin`), own);
   for (const language of ['rust', 'python']) {
    const decoded = runtimeCodec.decodeJson(root, new Uint8Array(readFileSync(join(directory, language, `${root}.bin`))));
    expect(decoded).toEqual(runtimeCodec.decodeJson(root, own));
   }
  }
 });
});
