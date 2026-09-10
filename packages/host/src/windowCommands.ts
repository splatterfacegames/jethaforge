import type { WindowHostSession } from './session';

export interface WindowCommandSource {
  getHost(): WindowHostSession | null;
  isReady(): boolean;
  isBusy(): boolean;
}
export interface WindowCommand {
  id: string;
  label: string;
  group: string;
  readonly disabled: boolean;
  readonly disabledReason: string | undefined;
  onInvoke(): Promise<void>;
}
export interface WindowPanelCommand { panelId: string; label: string; id?: string }

/** Actions are structurally compatible with the shared menu and command palette. */
export function createWindowCommands(options: { unavailableReason?: () => string } = {}) {
  let active: { source: WindowCommandSource } | undefined;
  const reason = (panelId?: string): string | undefined => {
    const source = active?.source;
    const host = source?.getHost();
    if (!host) return options.unavailableReason?.() ?? 'Window host is unavailable';
    if (!source!.isReady() || source!.isBusy()) return 'Window host is not ready';
    if (panelId !== undefined && !host.ownedPanelIds.includes(panelId)) return 'This window does not own the panel';
    if (panelId === undefined && !host.identity.secondary) return 'This is already the main window';
  };
  const invoke = async (panelId?: string) => {
    const unavailable = reason(panelId);
    if (unavailable) throw new Error(unavailable);
    const host = active!.source.getHost();
    if (!host) throw new Error('Window host is unavailable');
    if (panelId === undefined) await host.returnToMain();
    else await host.detachPanel(panelId);
  };
  return {
    register(source: WindowCommandSource): () => void {
      const registration = { source }; active = registration;
      return () => { if (active === registration) active = undefined; };
    },
    detachPanel: (panelId: string) => invoke(panelId),
    returnToMain: () => invoke(),
    canDetachPanel: (panelId: string) => reason(panelId) === undefined,
    actions(panels: readonly WindowPanelCommand[], returnCommand = { id: 'window.return-to-main', label: 'Return to main window' }): WindowCommand[] {
      return [
        ...panels.map(panel => ({
          id: panel.id ?? `window.detach.${panel.panelId}`, label: panel.label, group: 'Window',
          get disabled() { return reason(panel.panelId) !== undefined; },
          get disabledReason() { return reason(panel.panelId); },
          onInvoke: () => invoke(panel.panelId),
        })),
        { ...returnCommand, group: 'Window',
          get disabled() { return reason() !== undefined; },
          get disabledReason() { return reason(); }, onInvoke: () => invoke() },
      ];
    },
  };
}
