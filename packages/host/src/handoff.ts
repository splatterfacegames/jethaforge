/** Track accepted writes, including operations which leave a clean UI buffer. */
export function createPendingWrites() {
  const pending = new Set<Promise<unknown>>();
  return {
    get pendingCount() { return pending.size; },
    track<T>(operation: Promise<T>): Promise<T> {
      pending.add(operation);
      const cleanup = () => { pending.delete(operation); };
      void operation.then(cleanup, cleanup);
      // Preserve the caller's promise and its scheduling/acknowledgement order.
      return operation;
    },
    async settle(): Promise<boolean> {
      let succeeded = true;
      while (pending.size) {
        const results = await Promise.allSettled([...pending]);
        if (results.some(result => result.status === 'rejected' || result.value === false)) succeeded = false;
      }
      return succeeded;
    },
  };
}

export interface EditAuthority { canEdit(): boolean; canSave(): boolean }

/** Instance-scoped: a stale component cleanup cannot remove a newer authority. */
export function createEditAuthority(fallback: EditAuthority = { canEdit: () => true, canSave: () => true }) {
  let active: { authority: EditAuthority } | undefined;
  return {
    register(authority: EditAuthority): () => void {
      const registration = { authority };
      active = registration;
      return () => { if (active === registration) active = undefined; };
    },
    canEdit: () => (active?.authority ?? fallback).canEdit(),
    canSave: () => (active?.authority ?? fallback).canSave(),
  };
}

export interface HandoffGuardOptions<Host extends object> {
  getHost(): Host | null;
  isReady(): boolean;
  /** Must settle accepted writes as well as saving the visible buffer. */
  flushDraft(): Promise<boolean>;
  isDraftDirty(): boolean;
  onBusyChange?(busy: boolean): void;
  onError?(error: unknown): void;
}

/** Freeze input synchronously, flush, recheck identity, then transfer authority. */
export function createHandoffGuard<Host extends object>(options: HandoffGuardOptions<Host>) {
  let busy = false;
  let disposed = false;
  const reportError = (error: unknown) => {
    try { options.onError?.(error); } catch { /* Diagnostics cannot change the operation's outcome. */ }
  };
  return {
    get busy() { return busy; },
    async run<T>(operation: (host: Host) => Promise<T>, config: { allowBeforeReady?: boolean } = {}): Promise<T> {
      const host = options.getHost();
      if (disposed || !host) throw new Error('Window host is unavailable');
      if (busy || (!config.allowBeforeReady && !options.isReady())) throw new Error('Window host is not ready');
      busy = true;
      try {
        options.onBusyChange?.(true);
        if (!await options.flushDraft() || options.isDraftDirty()) throw new Error('Save the current draft before moving panels or changing projects');
        if (disposed || host !== options.getHost()) throw new Error('Window host is unavailable');
        if (!config.allowBeforeReady && !options.isReady()) throw new Error('Window host is not ready');
        return await operation(host);
      } catch (error) {
        // Diagnostics cannot replace the actual transfer failure.
        reportError(error);
        throw error;
      } finally {
        busy = false;
        try { options.onBusyChange?.(false); } catch (error) { reportError(error); }
      }
    },
    dispose() { disposed = true; },
  };
}
