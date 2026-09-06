import { beforeEach, describe, expect, it, vi } from 'vitest';
import { OperationJournal, OperationJournalError, type JournalStorage } from './journal';

describe('OperationJournal', () => {
  beforeEach(() => localStorage.clear());

  it('recovers exact bytes through a new instance after the original window is gone', () => {
    const original = new OperationJournal({ namespace: 'app/project-1' });
    const bytes = new Uint8Array([0, 1, 128, 255]);
    original.put('operation-1', bytes);
    bytes[0] = 99;
    const reopened = new OperationJournal({ namespace: 'app/project-1' });
    expect(reopened.list()).toEqual([{ operationId: 'operation-1', bytes: new Uint8Array([0, 1, 128, 255]) }]);
    const recovered = reopened.read('operation-1')!;
    recovered.bytes[0] = 17;
    expect(reopened.read('operation-1')!.bytes[0]).toBe(0);
  });

  it('keeps multiple windows operations and other project records independent', () => {
    const first = new OperationJournal({ namespace: 'app/project-1' });
    const second = new OperationJournal({ namespace: 'app/project-1' });
    const other = new OperationJournal({ namespace: 'app/project-2' });
    first.put('operation-b', new Uint8Array([2]));
    second.put('operation-a', new Uint8Array([1]));
    other.put('operation-a', new Uint8Array([9]));
    expect(first.list().map(entry => entry.operationId)).toEqual(['operation-a', 'operation-b']);
    second.remove('operation-a');
    expect(first.list().map(entry => entry.operationId)).toEqual(['operation-b']);
    expect(other.read('operation-a')!.bytes).toEqual(new Uint8Array([9]));
    expect(first.read('absent')).toBeUndefined();
  });

  it('accepts exact retries and refuses changed bytes under a retained identity', () => {
    const journal = new OperationJournal({ namespace: 'app/project' });
    journal.put('same-id', new Uint8Array([1, 2]));
    journal.put('same-id', new Uint8Array([1, 2]));
    expect(() => journal.put('same-id', new Uint8Array([1, 3]))).toThrow(expect.objectContaining({ code: 'IDEMPOTENCY_CONFLICT' }));
    expect(journal.read('same-id')!.bytes).toEqual(new Uint8Array([1, 2]));
  });

  it('throws on failed persistence so a caller cannot send an unjournaled operation', () => {
    const storage: JournalStorage = {
      length: 0, key: () => null, getItem: () => null,
      setItem: () => { throw new DOMException('Quota full', 'QuotaExceededError'); }, removeItem: () => {},
    };
    const journal = new OperationJournal({ namespace: 'app/project', storage });
    let sends = 0;
    expect(() => { journal.put('unsent', new Uint8Array([3])); sends++; }).toThrow(expect.objectContaining({ code: 'STORAGE_FAILED' }));
    expect(sends).toBe(0);
  });

  it('reports unavailable default storage and supports explicit storage injection', () => {
    const storage = localStorage;
    vi.spyOn(globalThis, 'localStorage', 'get').mockImplementation(() => { throw new DOMException('Denied', 'SecurityError'); });
    expect(() => new OperationJournal({ namespace: 'app/project' })).toThrow(expect.objectContaining({ code: 'STORAGE_UNAVAILABLE' }));
    const injected = new OperationJournal({ namespace: 'app/project', storage });
    injected.put('saved', new Uint8Array([1]));
    expect(injected.list()).toHaveLength(1);
  });

  it('retains malformed entries and fails recovery rather than interpreting them as absent', () => {
    const journal = new OperationJournal({ namespace: 'app/project' });
    journal.put('pending', new Uint8Array([1]));
    const key = localStorage.key(0)!;
    localStorage.setItem(key, '{broken');
    expect(() => journal.list()).toThrow(expect.objectContaining({ code: 'CORRUPT_RECORD' }));
    expect(() => journal.read('pending')).toThrow(OperationJournalError);
    expect(() => journal.put('pending', new Uint8Array([8]))).toThrow(OperationJournalError);
    expect(() => journal.put('replacement-id', new Uint8Array([8]))).toThrow(OperationJournalError);
    expect(localStorage.getItem(key)).toBe('{broken');
  });

  it('does not interpret or discard opaque requests with an unavailable domain descriptor', () => {
    const journal = new OperationJournal({ namespace: 'app/project' });
    const unknownRoot = new Uint8Array([255, 8, 0, 16]);
    journal.put('old-schema', unknownRoot);
    expect(new OperationJournal({ namespace: 'app/project' }).read('old-schema')!.bytes).toEqual(unknownRoot);
  });

  it.each([
    { version: 2, operationId: 'pending', bytes: [1] },
    { version: 1, operationId: 'different-id', bytes: [1] },
    { version: 1, operationId: 'pending', bytes: [256] },
    { version: 1, operationId: 'pending', bytes: [-1] },
    { version: 1, operationId: 'pending', bytes: [0.5] },
    { version: 1, operationId: 'pending', bytes: ['1'] },
    { version: 1, operationId: 'pending', bytes: [] },
  ])('preserves invalid persisted metadata or byte values without coercion: %j', record => {
    const journal = new OperationJournal({ namespace: 'app/project' });
    journal.put('pending', new Uint8Array([1]));
    const key = localStorage.key(0)!;
    const serialized = JSON.stringify(record);
    localStorage.setItem(key, serialized);
    expect(() => journal.list()).toThrow(expect.objectContaining({ code: 'CORRUPT_RECORD' }));
    expect(localStorage.getItem(key)).toBe(serialized);
  });

  it('refuses unusable storage configuration and retained requests beyond a reduced read limit', () => {
    for (const namespace of ['', ' ', 'x'.repeat(257)]) {
      expect(() => new OperationJournal({ namespace })).toThrow(expect.objectContaining({ code: 'INVALID_INPUT' }));
    }
    for (const maxBytes of [0, -1, 1.5, Infinity, 16_777_217]) {
      expect(() => new OperationJournal({ namespace: 'app/project', maxBytes })).toThrow(OperationJournalError);
    }
    const original = new OperationJournal({ namespace: 'app/project' });
    original.put('pending', new Uint8Array([1, 2]));
    const restricted = new OperationJournal({ namespace: 'app/project', maxBytes: 1 });
    expect(() => restricted.list()).toThrow(expect.objectContaining({ code: 'CORRUPT_RECORD' }));
    expect(original.read('pending')!.bytes).toEqual(new Uint8Array([1, 2]));
  });

  it('rejects unsafe IDs, empty data and oversized requests before writing', () => {
    const journal = new OperationJournal({ namespace: 'app/project', maxBytes: 4 });
    for (const id of ['', '../escape', 'a/b', 'a'.repeat(129)]) {
      expect(() => journal.put(id, new Uint8Array([1]))).toThrow(expect.objectContaining({ code: 'INVALID_INPUT' }));
    }
    expect(() => journal.put('empty', new Uint8Array())).toThrow(OperationJournalError);
    expect(() => journal.put('too-big', new Uint8Array(5))).toThrow(OperationJournalError);
    expect(journal.list()).toEqual([]);
    journal.put('boundary', new Uint8Array([0, 1, 254, 255]));
    expect(journal.read('boundary')!.bytes).toHaveLength(4);
  });

  it('reports read, enumeration and removal failures without hiding pending state', () => {
    const storage: JournalStorage = {
      get length(): number { throw new Error('read denied'); },
      key: () => null, getItem: () => { throw new Error('read denied'); }, setItem: () => {},
      removeItem: () => { throw new Error('write denied'); },
    };
    const journal = new OperationJournal({ namespace: 'app/project', storage });
    for (const action of [() => journal.list(), () => journal.read('pending'), () => journal.remove('pending')]) {
      expect(action).toThrow(expect.objectContaining({ code: 'STORAGE_FAILED' }));
    }
  });
});
