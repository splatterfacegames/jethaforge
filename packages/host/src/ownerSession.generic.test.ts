import { expect, it, vi } from 'vitest';
import { createOwnerSession, type OwnerSessionMessage, type OwnerSessionTransport } from './ownerSession';

type Selection = { documentId: string | null };
type Intent = { type: 'rename'; name: string };
type Message = OwnerSessionMessage<Selection, Intent>;
function fixture() {
  const listeners = new Set<(message: Message) => void>();
  const messages: Message[] = [];
  const transport: OwnerSessionTransport<Selection, Intent> = {
    async listen(listener) { listeners.add(listener); return () => { listeners.delete(listener); }; },
    async send(message) { messages.push(message); for (const listener of listeners) listener(message); },
  };
  const execute = vi.fn(async () => {});
  const base = { appId: 'drawing-tool', projectId: 'p', sessionId: 's', transport, ready: () => true,
    getSelection: () => ({ documentId: 'drawing-1', privateDraft: 'never on the wire' }),
    cleanSelection(raw: unknown): Selection {
      const value = raw as Selection;
      if (!value || (value.documentId !== null && typeof value.documentId !== 'string')) throw new Error('Invalid selection');
      return { documentId: value.documentId };
    },
    sameSelection: (a: Selection, b: Selection) => a.documentId === b.documentId,
    cleanIntent(raw: unknown): Intent {
      const value = raw as Intent;
      if (value?.type !== 'rename' || typeof value.name !== 'string') throw new Error('Invalid rename');
      return { type: 'rename', name: value.name };
    }, executeIntent: execute };
  const owner = createOwnerSession<Selection, Intent>({ ...base, identity: { windowId: 'main', generation: 1 }, ownsWorkspace: () => true });
  const remote = createOwnerSession<Selection, Intent>({ ...base, identity: { windowId: 'tool', generation: 1 }, ownsWorkspace: () => false });
  return { owner, remote, transport, messages, execute };
}
it('routes another application domain while sending only sanitized public data', async () => {
  const f = fixture();
  try {
    await f.owner.start(); await f.remote.start(); await f.remote.requestSelection();
    await f.remote.dispatchIntent({ type: 'rename', name: 'New drawing', privateDraft: 'secret' } as Intent);
    expect(f.execute).toHaveBeenCalledWith({ type: 'rename', name: 'New drawing' }, expect.objectContaining({ documentId: 'drawing-1' }));
    expect(JSON.stringify(f.messages)).not.toContain('privateDraft');
    expect(JSON.stringify(f.messages)).not.toContain('fileId');
  } finally { f.owner.dispose(); f.remote.dispose(); }
});
it('ignores foreign applications and malformed selections without replacing its routing baseline', async () => {
  const f = fixture();
  try {
    await f.owner.start(); await f.remote.start(); await f.remote.requestSelection();
    const selected = f.remote.getSelection();
    const announcement = f.messages.find(message => message.kind === 'selection')!;
    await f.transport.send({ ...announcement, appId: 'other-app' });
    await f.transport.send({ ...announcement, selection: { documentId: 99, sequence: 99, owner: { windowId: 'main', generation: 1 } } } as unknown as Message);
    expect(f.remote.getSelection()).toEqual(selected);
    expect(f.execute).not.toHaveBeenCalled();
  } finally { f.owner.dispose(); f.remote.dispose(); }
});
