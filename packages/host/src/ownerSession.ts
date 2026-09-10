/** Generic, application-scoped command routing to a live panel owner. */
export interface OwnerSessionIdentity { windowId: string; generation: number }
export type OwnerSelection<Selection extends object> = Selection & { sequence: number; owner: OwnerSessionIdentity };
interface Envelope { appId: string; projectId: string; sessionId: string; sender: OwnerSessionIdentity }
export type OwnerSessionMessage<Selection extends object, Intent> = Envelope & (
  | { kind: 'selection-request'; requestId: string }
  | { kind: 'selection'; selection: OwnerSelection<Selection>; requestId: string | null; recipient: OwnerSessionIdentity | null }
  | { kind: 'intent'; requestId: string; incarnation: string; requestSequence: number; expected: OwnerSelection<Selection>; intent: Intent }
  | { kind: 'result'; requestId: string; recipient: OwnerSessionIdentity; error: string | null });
export interface OwnerSessionTransport<Selection extends object, Intent> {
  listen(listener: (message: OwnerSessionMessage<Selection, Intent>) => void): Promise<() => void>;
  send(message: OwnerSessionMessage<Selection, Intent>): Promise<void> | void;
}
export interface OwnerSessionOptions<Selection extends object, Intent> {
  appId: string; projectId: string; sessionId: string; identity: OwnerSessionIdentity;
  transport: OwnerSessionTransport<Selection, Intent>;
  ownsWorkspace(): boolean; ready(): boolean; canExecute?(): boolean;
  getSelection(): Selection;
  /** Validate and copy ONLY transport-safe selection fields; throw for invalid input. */
  cleanSelection(value: unknown): Selection;
  sameSelection(a: Selection, b: Selection): boolean;
  /** Validate and copy an intent; never return arbitrary transport input unchecked. */
  cleanIntent(value: unknown): Intent;
  validateIntent?(intent: Intent, selection: Selection): void;
  executeIntent(intent: Intent, expected: OwnerSelection<Selection>): Promise<void>;
  timeoutMs?: number;
}
const sameOwner = (a: OwnerSessionIdentity, b: OwnerSessionIdentity) => a.windowId === b.windowId && a.generation === b.generation;
const identityValid = (value: unknown): value is OwnerSessionIdentity => {
  if (!value || typeof value !== 'object') return false;
  const v = value as OwnerSessionIdentity;
  return typeof v.windowId === 'string' && Number.isSafeInteger(v.generation) && v.generation >= 0;
};

/** Owner announcements are routing hints. Only the receiver's live host ownership authorizes writes. */
export function createOwnerSession<Selection extends object, Intent>(options: OwnerSessionOptions<Selection, Intent>) {
  const { transport } = options;
  const selectionValid = (value: unknown): value is OwnerSelection<Selection> => {
    if (!value || typeof value !== 'object') return false;
    const candidate = value as OwnerSelection<Selection>;
    if (!identityValid(candidate.owner) || !Number.isSafeInteger(candidate.sequence) || candidate.sequence < 0) return false;
    try { options.cleanSelection(candidate); return true; } catch { return false; }
  };
  const identity = { windowId: options.identity.windowId, generation: options.identity.generation };
  const envelope: Envelope = { appId: options.appId, projectId: options.projectId, sessionId: options.sessionId, sender: identity };
  let disposed = false;
  let unlisten: (() => void) | undefined;
  let starting: Promise<void> | undefined;
  let selection: OwnerSelection<Selection> | null = null;
  let local: OwnerSelection<Selection> | null = null;
  let sequence = 0;
  const incarnation = crypto.randomUUID();
  let requestSequence = 0;
  const listeners = new Set<(selection: OwnerSelection<Selection> | null) => void>();
  const pending = new Map<string, { owner: OwnerSessionIdentity | null; resolve(value: OwnerSelection<Selection> | void): void; reject(error: Error): void }>();
  // Keep small recent outcomes plus a high-water mark for each sender incarnation.
  // Evicted/reordered requests are rejected, never executed a second time.
  const requests = new Map<string, Promise<string | null>>();
  const completed: string[] = [];
  const highWater = new Map<string, number>();
  let inFlight = 0;
  let execution = Promise.resolve();
  const activeOwner = () => !disposed && options.ready() && options.ownsWorkspace();
  const send = async (body: Omit<Extract<OwnerSessionMessage<Selection, Intent>, { kind: 'selection-request' }>, keyof Envelope>
    | Omit<Extract<OwnerSessionMessage<Selection, Intent>, { kind: 'selection' }>, keyof Envelope>
    | Omit<Extract<OwnerSessionMessage<Selection, Intent>, { kind: 'intent' }>, keyof Envelope>
    | Omit<Extract<OwnerSessionMessage<Selection, Intent>, { kind: 'result' }>, keyof Envelope>) => { await transport.send({ ...envelope, ...body }); };
  const notify = (next: OwnerSelection<Selection>) => { selection = next; for (const listener of listeners) listener(next); };
  function current(): OwnerSelection<Selection> {
    const ids = options.cleanSelection(options.getSelection());
    if (!local || !options.sameSelection(local, ids)) local = { ...ids, sequence: ++sequence, owner: identity };
    return local;
  }
  async function publishSelection() {
    if (!activeOwner()) return;
    const value = current(); notify(value);
    await send({ kind: 'selection', selection: value, requestId: null, recipient: null });
  }
  function waitFor(requestId: string, owner: OwnerSessionIdentity | null, signal?: AbortSignal) {
    return new Promise<OwnerSelection<Selection> | void>((resolve, reject) => {
      if (disposed || signal?.aborted) { reject(new Error(disposed ? 'Owner session disposed' : 'Owner request cancelled')); return; }
      if (pending.size >= 128) { reject(new Error('Too many pending owner requests')); return; }
      const cleanup = () => { clearTimeout(timer); pending.delete(requestId); signal?.removeEventListener('abort', abort); };
      const fail = (error: Error) => { cleanup(); reject(error); };
      const abort = () => fail(new Error('Owner request cancelled; execution may already have occurred'));
      const timer = setTimeout(() => fail(new Error('Owner request timed out; resync selection before trying again')), options.timeoutMs ?? 5000);
      pending.set(requestId, { owner, resolve: value => { cleanup(); resolve(value); }, reject: fail });
      signal?.addEventListener('abort', abort, { once: true });
    });
  }
  async function requestSelection(): Promise<OwnerSelection<Selection>> {
    if (disposed) throw new Error('Owner session disposed');
    if (activeOwner()) { await publishSelection(); return current(); }
    const requestId = crypto.randomUUID();
    const result = waitFor(requestId, null);
    void send({ kind: 'selection-request', requestId }).catch(error => pending.get(requestId)?.reject(new Error(String(error))));
    return await result as OwnerSelection<Selection>;
  }
  async function dispatchIntent(raw: Intent, config: { signal?: AbortSignal } = {}): Promise<void> {
    if (disposed) throw new Error('Owner session disposed');
    const intent = options.cleanIntent(raw);
    if (config.signal?.aborted) throw new Error('Owner request cancelled');
    if (activeOwner()) notify(current());
    if (!selection) throw new Error('Selection unavailable; resync selection');
    const requestId = crypto.randomUUID();
    const expected = { ...options.cleanSelection(selection), sequence: selection.sequence, owner: { ...selection.owner } };
    const result = waitFor(requestId, expected.owner, config.signal);
    if (pending.has(requestId)) {
      const message: OwnerSessionMessage<Selection, Intent> = { ...envelope, kind: 'intent', requestId, incarnation, requestSequence: ++requestSequence, expected, intent };
      if (sameOwner(expected.owner, identity)) receive(message);
      else void send(message).catch(error => pending.get(requestId)?.reject(new Error(String(error))));
    }
    await result;
  }
  function receive(message: OwnerSessionMessage<Selection, Intent>) {
    if (disposed || !message || message.appId !== options.appId || message.projectId !== options.projectId
      || message.sessionId !== options.sessionId || !identityValid(message.sender)) return;
    if (message.kind === 'selection-request') {
      if (activeOwner() && typeof message.requestId === 'string') void send({ kind: 'selection', selection: current(), requestId: message.requestId, recipient: message.sender }).catch(() => {});
    } else if (message.kind === 'selection') {
      if (!selectionValid(message.selection) || !sameOwner(message.sender, message.selection.owner)
        || (message.recipient && (!identityValid(message.recipient) || !sameOwner(message.recipient, identity)))) return;
      if (activeOwner() && !sameOwner(message.sender, identity)) return;
      if (selection && sameOwner(selection.owner, message.selection.owner) && message.selection.sequence < selection.sequence) return;
      const value = message.selection;
      notify({ ...options.cleanSelection(value), sequence: value.sequence, owner: { windowId: value.owner.windowId, generation: value.owner.generation } });
      if (message.requestId && pending.get(message.requestId)?.owner === null) pending.get(message.requestId)?.resolve(selection!);
    } else if (message.kind === 'result') {
      if (!identityValid(message.recipient) || !sameOwner(message.recipient, identity)) return;
      const request = pending.get(message.requestId);
      if (!request?.owner || !sameOwner(request.owner, message.sender)) return;
      if (message.error === null) request.resolve();
      else if (typeof message.error === 'string') request.reject(new Error(message.error));
    } else if (message.kind === 'intent') {
      if (typeof message.requestId !== 'string' || typeof message.incarnation !== 'string' || !message.incarnation
        || !Number.isSafeInteger(message.requestSequence) || message.requestSequence < 1
        || !selectionValid(message.expected) || !sameOwner(message.expected.owner, identity)) return;
      const senderKey = JSON.stringify([message.sender.windowId, message.sender.generation, message.incarnation]);
      const key = JSON.stringify([senderKey, message.requestId, message.requestSequence]);
      let result = requests.get(key);
      if (!result) {
        if (message.requestSequence <= (highWater.get(senderKey) ?? 0)) result = Promise.resolve('Expired owner request; resync selection');
        else {
          highWater.set(senderKey, message.requestSequence);
          if (inFlight >= 128) result = Promise.resolve('Session owner is busy; too many pending requests');
          else {
            inFlight++;
            result = execution.then(async () => {
              if (!activeOwner()) throw new Error('Session owner is unavailable or changed');
              if (options.canExecute && !options.canExecute()) throw new Error('Session owner is busy');
              const value = current();
              if (message.expected.sequence !== value.sequence || !options.sameSelection(message.expected, value)) throw new Error('Stale selection; resync selection');
              const intent = options.cleanIntent(message.intent);
              options.validateIntent?.(intent, value);
              await options.executeIntent(intent, value);
              // A failed announcement must not turn a completed write into a failed write.
              await publishSelection().catch(() => {});
              return null;
            }).catch(error => error instanceof Error ? error.message : String(error));
            requests.set(key, result);
            execution = result.then(() => {
              inFlight--;
              if (disposed) return;
              completed.push(key);
              if (completed.length > 256) requests.delete(completed.shift()!);
            });
          }
        }
      }
      void result.then(error => {
        if (disposed) return;
        const response: OwnerSessionMessage<Selection, Intent> = { ...envelope, kind: 'result', requestId: message.requestId, recipient: message.sender, error };
        if (sameOwner(message.sender, identity)) receive(response);
        else return transport.send(response);
      }).catch(() => {});
    }
  }
  /** Installs the listener only. Once the host is ready, explicitly request/publish selection. */
  function start(): Promise<void> {
    if (disposed) return Promise.reject(new Error('Owner session disposed'));
    return starting ??= (async () => {
      const stop = await transport.listen(receive);
      if (disposed) { stop(); return; }
      unlisten = stop;
    })().catch(error => { starting = undefined; throw error; });
  }
  function dispose() {
    if (disposed) return;
    disposed = true; unlisten?.(); unlisten = undefined;
    for (const request of pending.values()) request.reject(new Error('Owner session disposed'));
    listeners.clear(); requests.clear(); completed.length = 0; highWater.clear(); selection = null; local = null;
  }
  return { start, dispose, publishSelection, requestSelection, dispatchIntent, getSelection: () => selection,
    subscribe(listener: (selection: OwnerSelection<Selection> | null) => void) { if (!disposed) listeners.add(listener); return () => { listeners.delete(listener); }; } };
}
