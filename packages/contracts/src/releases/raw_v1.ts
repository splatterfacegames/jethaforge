// Frozen raw-codec/v1 artifact-reader policy (TypeScript capture).
// Self-contained strict traversal, presence probe, budget accounting and
// complete-tuple payload dispatch. Public entrypoints accept the stable public
// limit/budget argument shapes declared below; nothing here imports the mutable
// current codec. Do not edit; changes require a new release.
export interface DecodeBudget { tables: number; apparentBytes: number }
export interface DecodeLimits { maxBytes?: number; maxDepth?: number; maxStringBytes?: number; maxTables?: number; maxApparentBytes?: number; stringLimits?: Readonly<Record<string, number>> }
const fail = (message: string): never => { throw new Error(message); };

export interface RawLimits {
  maxBytes: number;
  maxDepth: number;
  maxTables: number;
  maxApparentBytes: number;
  maxStringBytes: number;
  stringLimits: Readonly<Record<string, number>>;
}
export function normalizeLimits(limits: DecodeLimits = {}): RawLimits {
  const pick = (value: number | undefined, bound: number, minimum = 1): number => {
    if (value === undefined) return bound;
    if (!Number.isInteger(value) || value < minimum || value > bound) fail('Invalid decode limits');
    return value;
  };
  const stringLimits = limits.stringLimits ?? {};
  if (Object.values(stringLimits).some((n) => !Number.isInteger(n) || n < 1 || n > 16777216)) fail('Invalid string limits');
  return {
    maxBytes: pick(limits.maxBytes, 16777216, 8),
    maxDepth: pick(limits.maxDepth, 64),
    maxTables: pick(limits.maxTables, 100000),
    maxApparentBytes: pick(limits.maxApparentBytes, 67108864),
    maxStringBytes: pick(limits.maxStringBytes, 16777216),
    stringLimits: { ...stringLimits },
  };
}
function normalizeBudget(budget: DecodeBudget | undefined, limits: RawLimits): DecodeBudget {
  const b = budget ?? { tables: 0, apparentBytes: 0 };
  if (!b || typeof b !== 'object') fail('Invalid decode budget');
  if (!Number.isSafeInteger(b.tables) || b.tables < 0 || b.tables > limits.maxTables) fail('Invalid decode budget');
  if (!Number.isSafeInteger(b.apparentBytes) || b.apparentBytes < 0 || b.apparentBytes > limits.maxApparentBytes) fail('Invalid decode budget');
  return b;
}
function normalizeDepth(depth: number, limits: RawLimits): number {
  if (!Number.isSafeInteger(depth) || depth < 0 || depth >= limits.maxDepth) fail('Invalid decode depth');
  return depth;
}

/// Checked vtable/field bounds probe; returns whether the field slot is present
/// without guessing presence from a vector's length.
export function tableFieldPresent(bytes: Uint8Array, tableOffset: number, fieldId: number): boolean {
  if (!Number.isSafeInteger(tableOffset) || !Number.isSafeInteger(fieldId) || fieldId < 0 || fieldId > 65535) fail('Invalid field reference');
  if (tableOffset < 0 || tableOffset + 4 > bytes.length || tableOffset % 4 !== 0) fail('Invalid table offset');
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const vtable = tableOffset - view.getInt32(tableOffset, true);
  if (vtable < 0 || vtable % 2 !== 0 || vtable + 4 > bytes.length) fail('Invalid vtable');
  const size = view.getUint16(vtable, true);
  const objectSize = view.getUint16(vtable + 2, true);
  if (size < 4 || size % 2 !== 0 || objectSize < 4) fail('Invalid vtable');
  if (vtable + size > bytes.length || tableOffset + objectSize > bytes.length) fail('Buffer bounds violation');
  const slot = 4 + fieldId * 2;
  return slot < size && view.getUint16(vtable + slot, true) !== 0;
}

const INT_WIDTHS: Record<string, number> = { Bool: 1, Byte: 1, UByte: 1, Short: 2, UShort: 2, Int: 4, UInt: 4, Long: 8, ULong: 8 };
const FLOAT_WIDTHS: Record<string, number> = { Float: 4, Double: 8 };

/// Bounded strict verification of one buffer against descriptor metadata:
/// identifier, enum membership, presence, UTF-8, canonical bools, finite floats,
/// ranges/alignment/offsets, shared cumulative budget and depth. Verification
/// establishes validity only for the bytes actually traversed.
export function verifyBuffer(metadata: any, root: string, bytes: Uint8Array, limits: DecodeLimits | undefined, budget: DecodeBudget | undefined, initialDepth: number): void {
  const lim = normalizeLimits(limits);
  const b = normalizeBudget(budget, lim);
  const depth = normalizeDepth(initialDepth, lim);
  if (bytes.length < 4 || bytes.length > lim.maxBytes) fail('Invalid buffer size');
  const objects = metadata?.objects;
  if (!objects || typeof objects !== 'object' || !objects[root]) fail('Unknown root');
  const identifier = metadata.identifiers?.[root];
  if (identifier !== undefined && (bytes.length < 8 || String.fromCharCode(...bytes.subarray(4, 8)) !== identifier)) fail('Invalid root identifier');
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const charge = (count: number) => { b.apparentBytes += count; if (b.apparentBytes > lim.maxApparentBytes) fail('Apparent size limit exceeded'); };
  const bounds = (p: number, n: number) => { if (!Number.isSafeInteger(p) || !Number.isSafeInteger(n) || p < 0 || n < 0 || p + n > bytes.length) fail('Buffer bounds violation'); };
  const aligned = (p: number, w: number) => { if (p % w !== 0) fail('Misaligned field'); };
  const u16 = (p: number) => { bounds(p, 2); aligned(p, 2); return view.getUint16(p, true); };
  const u32 = (p: number) => { bounds(p, 4); aligned(p, 4); return view.getUint32(p, true); };
  const indirect = (p: number) => { const offset = u32(p); if (offset < 4) fail('Invalid offset'); return p + offset; };
  const width = (base: string) => INT_WIDTHS[base] ?? FLOAT_WIDTHS[base] ?? (base === 'String' || base === 'Obj' || base === 'Vector' ? 4 : fail('Unsupported descriptor type'));
  const enumValues = (t: any, base: string): any[] | undefined => {
    if (!(base in INT_WIDTHS) || base === 'Bool') return undefined;
    const index = t?.index;
    if (!Number.isInteger(index) || index < 0) return undefined;
    const values = metadata.enums?.[String(index)]?.values;
    return values && typeof values === 'object' ? Object.values(values) : undefined;
  };
  const enumMember = (t: any, base: string, p: number) => {
    const values = enumValues(t, base);
    if (!values) return;
    const w = INT_WIDTHS[base];
    bounds(p, w); aligned(p, w);
    const v = w === 8 ? (base === 'Long' ? view.getBigInt64(p, true) : view.getBigUint64(p, true))
      : base === 'Byte' ? BigInt(view.getInt8(p))
      : base === 'Short' ? BigInt(view.getInt16(p, true))
      : base === 'Int' ? BigInt(view.getInt32(p, true))
      : w === 1 ? BigInt(view.getUint8(p))
      : w === 2 ? BigInt(view.getUint16(p, true))
      : BigInt(view.getUint32(p, true));
    if (!values.some((x) => BigInt(x) === v)) fail('Unknown enum value');
  };
  const enumDefault = (f: any) => {
    const t = f.type;
    const base = t?.base_type;
    const values = enumValues(t, base);
    if (values && !values.some((x) => String(x) === String(f.default_integer))) fail('Unknown enum value');
  };
  const scalar = (t: any, base: string, p: number) => {
    const w = width(base);
    bounds(p, w); aligned(p, w);
    if (base === 'Bool') { if (view.getUint8(p) > 1) fail('Invalid bool'); }
    else if (base === 'Float') { if (!Number.isFinite(view.getFloat32(p, true))) fail('Expected finite physical quantity'); }
    else if (base === 'Double') { if (!Number.isFinite(view.getFloat64(p, true))) fail('Expected finite physical quantity'); }
  };
  const string = (p: number, name: string) => {
    const start = indirect(p);
    const n = u32(start);
    if (n > (lim.stringLimits[name] ?? lim.maxStringBytes)) fail('String byte limit exceeded');
    bounds(start + 4, n + 1);
    charge(n + 5);
    if (bytes[start + 4 + n] !== 0) fail('Missing string terminator');
    // Fatal UTF-8 validation without retaining a decoded string.
    new TextDecoder('utf-8', { fatal: true }).decode(bytes.subarray(start + 4, start + 4 + n));
  };
  const table = (name: string, p: number, depth: number): void => {
    if (depth >= lim.maxDepth) fail('Maximum nesting depth exceeded');
    b.tables += 1;
    if (b.tables > lim.maxTables) fail('Table limit exceeded');
    bounds(p, 4); aligned(p, 4);
    const vt = p - view.getInt32(p, true);
    const size = u16(vt); const objectSize = u16(vt + 2);
    if (size < 4 || size % 2 !== 0 || objectSize < 4 || vt < 0) fail('Invalid vtable');
    bounds(vt, size); bounds(p, objectSize); charge(size + objectSize);
    const fields = objects[name]?.fields;
    if (!Array.isArray(fields)) fail('Unknown root');
    for (const f of fields) {
      if (f.deprecated) continue;
      const t = f.type; const base = t.base_type;
      const slot = 4 + f.id * 2;
      const offset = slot < size ? u16(vt + slot) : 0;
      if (offset === 0) {
        if (f.required) fail('Required field absent');
        enumDefault(f);
        continue;
      }
      const w = width(base);
      if (offset < 4 || offset + w > objectSize) fail('Field outside table');
      const at = p + offset;
      if (base === 'Obj') table(t.object, indirect(at), depth + 1);
      else if (base === 'String') string(at, f.name);
      else if (base === 'Vector') {
        const start = indirect(at);
        const n = u32(start);
        if (n > 1000000) fail('Vector limit exceeded');
        const element = t.element;
        const ew = width(element);
        const data = start + 4;
        bounds(data, n * ew); aligned(data, ew); charge(4 + n * ew);
        for (let i = 0; i < n; i++) {
          const at = data + i * ew;
          if (element === 'Obj') table(t.object, indirect(at), depth + 1);
          else if (element === 'String') string(at, f.name);
          else { scalar(t, element, at); enumMember(t, element, at); }
        }
      } else { scalar(t, base, at); enumMember(t, base, at); }
    }
  };
  table(root, indirect(0), depth);
}

// Immutable raw payload registration: the complete (catalog_revision, kind,
// descriptor_sha256, root) tuple selects one retained reader before bytes are
// examined. Raw registrations are not operation capabilities.


export type VerifyRootFn = (root: string, bytes: Uint8Array, limits: DecodeLimits, budget: DecodeBudget, initialDepth: number) => void;

export interface RegisteredRawCodec {
  metadata: any;
  verifyRoot: VerifyRootFn;
}
export interface PayloadBinding {
  catalog_revision: string;
  kind: string;
  descriptor_sha256: string;
  root: string;
}

export class RawPayloadDispatch {
  private readonly entries = new Map<string, VerifyRootFn>();
  constructor(codecs: readonly RegisteredRawCodec[]) {
    const pairs = new Map<string, string>();
    for (const codec of codecs) {
      if (!codec || typeof codec.verifyRoot !== 'function') fail('Invalid raw codec registration');
      const catalog = codec.metadata?.payload_catalog ?? {};
      const digest = codec.metadata?.descriptor_sha256;
      if (typeof digest !== 'string' || !digest) fail('Missing descriptor digest');
      for (const [key, record] of Object.entries<any>(catalog)) {
        const split = key.split('|');
        if (split.length !== 2 || !split[0] || !split[1]) fail('Invalid binding');
        const [revision, kind] = split;
        for (const field of ['catalog_revision', 'kind', 'descriptor_sha256', 'root'] as const) {
          if (typeof record?.[field] !== 'string' || !record[field] || record[field].includes('|')) fail('Malformed payload registration');
        }
        if (record.catalog_revision !== revision || record.kind !== kind) fail('Payload registration does not match its catalog key');
        if (record.descriptor_sha256 !== digest) fail('Payload registration digest must be the bundle digest');
        const object = codec.metadata?.objects?.[record.root];
        const namespace = object?.namespace;
        if (!object || typeof namespace !== 'string' || record.input_type !== `${namespace}.${record.root}`) fail('Payload registration must name a qualified bundle root');
        const tuple = `${revision}|${kind}|${digest}|${record.root}`;
        if (this.entries.has(tuple)) fail('Duplicate payload registration');
        const previous = pairs.get(`${revision}|${kind}`);
        if (previous !== undefined && previous !== `${digest}|${record.root}`) fail('Conflicting payload registration for catalog/kind');
        pairs.set(`${revision}|${kind}`, `${digest}|${record.root}`);
        this.entries.set(tuple, codec.verifyRoot);
      }
    }
  }
  /// The full tuple selects the verifier; there is no latest-reader fallback.
  verifyWithBudget(binding: PayloadBinding, bytes: Uint8Array, limits: DecodeLimits, budget: DecodeBudget, initialDepth: number): void {
    const tuple = `${binding?.catalog_revision}|${binding?.kind}|${binding?.descriptor_sha256}|${binding?.root}`;
    const verify = this.entries.get(tuple) ?? fail('SCHEMA_INCOMPATIBLE: unknown payload registration');
    verify(binding.root, bytes, limits, budget, initialDepth);
  }
}
