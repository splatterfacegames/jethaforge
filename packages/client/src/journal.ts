export interface JournalStorage {
  readonly length: number;
  key(index: number): string | null;
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

export interface PendingOperation {
  operationId: string;
  bytes: Uint8Array;
}

export interface OperationJournalOptions {
  namespace: string;
  storage?: JournalStorage;
  maxBytes?: number;
}

export type OperationJournalErrorCode =
  | 'STORAGE_UNAVAILABLE'
  | 'STORAGE_FAILED'
  | 'INVALID_INPUT'
  | 'CORRUPT_RECORD'
  | 'IDEMPOTENCY_CONFLICT';

export class OperationJournalError extends Error {
  constructor(readonly code: OperationJournalErrorCode, message: string, options?: ErrorOptions) {
    super(message, options);
    this.name = 'OperationJournalError';
  }
}

const validId = /^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$/;

/** Durable opaque request storage, never a dispatcher or a domain schema.
 * Persist before sending; remove only after reconciling a terminal outcome.
 * Each operation has its own key, so independent windows do not overwrite one
 * another's pending work. Supply globally unique operation IDs: Storage has no
 * cross-window compare-and-swap for simultaneous claims of the same fresh ID.
 */
export class OperationJournal {
  private readonly storage: JournalStorage;
  private readonly prefix: string;
  private readonly maxBytes: number;

  constructor(options: OperationJournalOptions) {
    if (!options || typeof options.namespace !== 'string' || !options.namespace.trim() || options.namespace.length > 256) {
      throw new OperationJournalError('INVALID_INPUT', 'A nonempty application/project namespace of at most 256 characters is required.');
    }
    this.maxBytes = options.maxBytes ?? 1_048_576;
    if (!Number.isSafeInteger(this.maxBytes) || this.maxBytes < 1 || this.maxBytes > 16_777_216) {
      throw new OperationJournalError('INVALID_INPUT', 'maxBytes must be an integer from 1 to 16777216.');
    }
    // JSON tuple components preserve namespace code units without key delimiters
    // colliding, including callers whose namespace contains percent signs or '/'.
    this.prefix = `tools-frontend:operation-journal:v1:${JSON.stringify(options.namespace)}:`;
    if (options.storage !== undefined) {
      this.storage = options.storage;
    } else {
      try {
        const storage = globalThis.localStorage;
        if (!storage) throw new Error('localStorage is unavailable in this host.');
        this.storage = storage;
      } catch (cause) {
        throw new OperationJournalError('STORAGE_UNAVAILABLE', 'Pending-operation storage is unavailable; no request may be sent.', { cause });
      }
    }
  }

  /** Re-enumerates shared storage on every call; no window-local record cache.
   * A corrupt entry fails the whole recovery read and is never deleted.
   * Concurrent writers may require another enumeration; this is not a database
   * snapshot or a lock granting a window exclusive permission to dispatch.
   */
  list(): PendingOperation[] {
    const keys = this.access('enumerate', () => {
      const found = new Set<string>();
      for (let i = 0, length = this.storage.length; i < length; i++) {
        const key = this.storage.key(i);
        if (key?.startsWith(this.prefix)) found.add(key);
      }
      return [...found].sort();
    });
    const entries: PendingOperation[] = [];
    for (const key of keys) {
      const operationId = key.slice(this.prefix.length);
      if (!validId.test(operationId)) throw new OperationJournalError('CORRUPT_RECORD', 'A pending record has an invalid operation identity.');
      const entry = this.read(operationId);
      if (entry) entries.push(entry);
    }
    return entries;
  }

  read(operationId: string): PendingOperation | undefined {
    const key = this.key(operationId);
    const value = this.access('read', () => this.storage.getItem(key));
    if (value === null) return undefined;
    // Number-encoded bytes take at most four text characters each. Check text
    // size before parsing untrusted storage so a corrupt record is bounded.
    if (typeof value !== 'string' || value.length > this.maxBytes * 4 + 256) {
      throw new OperationJournalError('CORRUPT_RECORD', `Pending operation ${operationId} exceeds the configured size limit.`);
    }
    try {
      const record: unknown = JSON.parse(value);
      if (typeof record !== 'object' || record === null || !('version' in record) || record.version !== 1
        || !('operationId' in record) || record.operationId !== operationId || !('bytes' in record)
        || !Array.isArray(record.bytes) || record.bytes.length < 1 || record.bytes.length > this.maxBytes
        || !record.bytes.every((byte: unknown) => typeof byte === 'number' && Number.isInteger(byte) && byte >= 0 && byte <= 255)) {
        throw new Error('Invalid pending-record shape, identity or byte values.');
      }
      return { operationId, bytes: Uint8Array.from(record.bytes) };
    } catch (cause) {
      throw new OperationJournalError('CORRUPT_RECORD', `Pending operation ${operationId} cannot be recovered; its record is retained.`, { cause });
    }
  }

  put(operationId: string, bytes: Uint8Array): void {
    const key = this.key(operationId);
    if (!(bytes instanceof Uint8Array) || bytes.byteLength < 1 || bytes.byteLength > this.maxBytes) {
      throw new OperationJournalError('INVALID_INPUT', `Pending bytes must contain 1 to ${this.maxBytes} bytes.`);
    }
    // Block admission if any retained record cannot be recovered, including when
    // a caller mistakenly attempts a fresh identity after a recovery error.
    const retained = this.list().find(entry => entry.operationId === operationId);
    if (retained) {
      if (!equalBytes(retained.bytes, bytes)) {
        throw new OperationJournalError('IDEMPOTENCY_CONFLICT', `Operation ${operationId} already has different pending bytes.`);
      }
      return;
    }
    const serialized = JSON.stringify({ version: 1, operationId, bytes: Array.from(bytes) });
    this.access('write', () => this.storage.setItem(key, serialized));
    const saved = this.read(operationId);
    if (!saved || !equalBytes(saved.bytes, bytes)) {
      throw new OperationJournalError('STORAGE_FAILED', 'Pending request persistence could not be verified; no request may be sent.');
    }
  }

  remove(operationId: string): void {
    const key = this.key(operationId);
    this.access('remove', () => this.storage.removeItem(key));
    if (this.access('verify removal', () => this.storage.getItem(key)) !== null) {
      throw new OperationJournalError('STORAGE_FAILED', 'The reconciled pending record could not be removed.');
    }
  }

  private key(operationId: string): string {
    if (typeof operationId !== 'string' || !validId.test(operationId)) {
      throw new OperationJournalError('INVALID_INPUT', 'Operation identity must be 1 to 128 safe ASCII identifier characters.');
    }
    return this.prefix + operationId;
  }

  private access<T>(action: string, run: () => T): T {
    try { return run(); }
    catch (cause) {
      throw new OperationJournalError('STORAGE_FAILED', `Unable to ${action} pending-operation storage.`, { cause });
    }
  }
}

function equalBytes(left: Uint8Array, right: Uint8Array): boolean {
  return left.byteLength === right.byteLength && left.every((byte, index) => byte === right[index]);
}
