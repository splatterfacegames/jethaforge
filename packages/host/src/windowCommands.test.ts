import { expect, it, vi } from 'vitest';
import { createWindowCommands } from './windowCommands';
import type { WindowHostSession } from './session';

function fixture(secondary = false) {
  let busy = false; let ready = true;
  const host = { identity: { secondary }, ownedPanelIds: ['editor'], detachPanel: vi.fn(async () => {}), returnToMain: vi.fn(async () => {}) } as unknown as WindowHostSession;
  const commands = createWindowCommands();
  const stop = commands.register({ getHost: () => host, isReady: () => ready, isBusy: () => busy });
  return { commands, host, stop, busy: (value: boolean) => { busy = value; }, ready: (value: boolean) => { ready = value; } };
}
it('provides menu/palette actions which recheck readiness and ownership at invocation', async () => {
  const f = fixture(); const [detach, returned] = f.commands.actions([{ panelId: 'editor', label: 'Move editor to new window' }]);
  expect(detach.disabled).toBe(false); expect(returned.disabled).toBe(true);
  await detach.onInvoke(); expect(f.host.detachPanel).toHaveBeenCalledWith('editor');
  f.busy(true); expect(detach.disabled).toBe(true); await expect(detach.onInvoke()).rejects.toThrow('not ready');
  f.busy(false); f.ready(false); await expect(detach.onInvoke()).rejects.toThrow('not ready');
  f.ready(true); await expect(f.commands.detachPanel('another-panel')).rejects.toThrow('does not own');
  expect(f.host.detachPanel).toHaveBeenCalledOnce();
});
it('returns a child window through the same command catalog', async () => {
  const f = fixture(true); const action = f.commands.actions([])[0];
  expect(action.disabled).toBe(false); await action.onInvoke(); expect(f.host.returnToMain).toHaveBeenCalledOnce();
  f.stop(); expect(action.disabled).toBe(true); await expect(action.onInvoke()).rejects.toThrow('unavailable');
});
it('keeps replacement registrations alive when the previous lifecycle cleans up', async () => {
  const f = fixture(); const replacement = fixture();
  f.commands.register({ getHost: () => replacement.host, isReady: () => true, isBusy: () => false }); f.stop();
  await f.commands.detachPanel('editor'); expect(replacement.host.detachPanel).toHaveBeenCalledOnce(); expect(f.host.detachPanel).not.toHaveBeenCalled();
});
