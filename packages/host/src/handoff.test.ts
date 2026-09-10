import { describe, expect, it, vi } from 'vitest';
import { createEditAuthority, createHandoffGuard, createPendingWrites } from './handoff';

function deferred<T>() { let resolve!: (value: T) => void; let reject!: (error: Error) => void; const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; }); return { promise, resolve, reject }; }

describe('handoff safety', () => {
  it('waits for accepted clean-buffer writes and writes added while settling', async () => {
    const writes = createPendingWrites(); const first = deferred<void>(); const second = deferred<void>();
    expect(writes.track(first.promise)).toBe(first.promise);
    let settled = false; const settling = writes.settle().then(value => { settled = value; });
    writes.track(second.promise); first.resolve(); await Promise.resolve();
    expect(settled).toBe(false); second.resolve(); await settling;
    expect(settled).toBe(true); expect(writes.pendingCount).toBe(0);
  });
  it.each(['reject', 'false'] as const)('refuses a failed pending write (%s)', async mode => {
    const writes = createPendingWrites(); const pending = deferred<boolean>(); writes.track(pending.promise);
    const settling = writes.settle();
    if (mode === 'reject') pending.reject(new Error('disk full')); else pending.resolve(false);
    await expect(settling).resolves.toBe(false);
  });
  it('freezes before flushing, rejects concurrent transfers, and restores editing after failure', async () => {
    const flush = deferred<boolean>(); const host = {}; let frozen = false;
    const guard = createHandoffGuard({ getHost: () => host, isReady: () => true,
      flushDraft: () => { expect(frozen).toBe(true); return flush.promise; }, isDraftDirty: () => false,
      onBusyChange: value => { frozen = value; } });
    const transfer = vi.fn(async () => {}); const moving = guard.run(transfer);
    expect(frozen).toBe(true); await expect(guard.run(transfer)).rejects.toThrow('not ready');
    flush.resolve(false); await expect(moving).rejects.toThrow('Save the current draft');
    expect(transfer).not.toHaveBeenCalled(); expect(frozen).toBe(false);
  });
  it.each(['dirty', 'replacement', 'disposed'] as const)('refuses transfer after flush when %s', async mode => {
    const flush = deferred<boolean>(); let host = {}; let dirty = false;
    const guard = createHandoffGuard({ getHost: () => host, isReady: () => true, flushDraft: () => flush.promise, isDraftDirty: () => dirty });
    const transfer = vi.fn(async () => {}); const moving = guard.run(transfer);
    if (mode === 'dirty') dirty = true; if (mode === 'replacement') host = {}; if (mode === 'disposed') guard.dispose();
    flush.resolve(true); await expect(moving).rejects.toThrow(); expect(transfer).not.toHaveBeenCalled(); expect(guard.busy).toBe(false);
  });
  it('allows explicit close before readiness but still requires a successful flush', async () => {
    const host = {}; const close = vi.fn(async value => { expect(value).toBe(host); });
    const guard = createHandoffGuard({ getHost: () => host, isReady: () => false, flushDraft: async () => true, isDraftDirty: () => false });
    await expect(guard.run(close)).rejects.toThrow('not ready');
    await guard.run(close, { allowBeforeReady: true }); expect(close).toHaveBeenCalledOnce();
  });
  it('rechecks readiness after an asynchronous flush', async () => {
    const flush = deferred<boolean>(); let ready = true; const host = {};
    const transfer = vi.fn(async () => {});
    const guard = createHandoffGuard({ getHost: () => host, isReady: () => ready,
      flushDraft: () => flush.promise, isDraftDirty: () => false });
    const moving = guard.run(transfer); ready = false; flush.resolve(true);
    await expect(moving).rejects.toThrow('not ready'); expect(transfer).not.toHaveBeenCalled();
  });
  it.each([true, false])('preserves the transfer outcome when cleanup diagnostics throw (success=%s)', async succeeded => {
    const host = {}; const primary = new Error('transfer failed'); const cleanup = new Error('subscriber failed');
    const onError = vi.fn(() => { throw new Error('diagnostic failed'); });
    const guard = createHandoffGuard({ getHost: () => host, isReady: () => true,
      flushDraft: async () => true, isDraftDirty: () => false, onError,
      onBusyChange: busy => { if (!busy) throw cleanup; } });
    const moving = guard.run(async () => { if (!succeeded) throw primary; return 'committed'; });
    if (succeeded) await expect(moving).resolves.toBe('committed'); else await expect(moving).rejects.toBe(primary);
    expect(onError).toHaveBeenCalledWith(cleanup); expect(guard.busy).toBe(false);
  });
  it('keeps edit and flush authority distinct and ignores stale unregister callbacks', () => {
    const authority = createEditAuthority(); const other = createEditAuthority();
    const old = authority.register({ canEdit: () => true, canSave: () => true });
    const current = authority.register({ canEdit: () => false, canSave: () => true }); old();
    expect(authority.canEdit()).toBe(false); expect(authority.canSave()).toBe(true); expect(other.canEdit()).toBe(true);
    current(); expect(authority.canEdit()).toBe(true);
  });
});
