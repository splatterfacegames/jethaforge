// Immutable raw payload registration: the complete (catalog_revision, kind,
// descriptor_sha256, root) tuple selects one retained reader before bytes are
// examined. Raw registrations are not operation capabilities.
import type { DecodeBudget, DecodeLimits } from './projection';

const fail = (message: string): never => { throw new Error(message); };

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
