export interface ModalEntry {
  readonly parent: ModalEntry | null;
  dialog: HTMLDivElement | null;
}

const entries: ModalEntry[] = [];
const listeners = new Set<() => void>();

function isDescendant(candidate: ModalEntry, ancestor: ModalEntry): boolean {
  for (let parent = candidate.parent; parent; parent = parent.parent) {
    if (parent === ancestor) return true;
  }
  return false;
}

function emit(): void {
  for (const listener of [...listeners]) listener();
}

export function registerModal(entry: ModalEntry): () => void {
  if (entries.includes(entry)) return () => {};
  const firstDescendant = entries.findIndex((candidate) => isDescendant(candidate, entry));
  entries.splice(firstDescendant < 0 ? entries.length : firstDescendant, 0, entry);
  emit();
  let active = true;
  return () => {
    if (!active) return;
    active = false;
    const index = entries.indexOf(entry);
    if (index < 0) return;
    entries.splice(index, 1);
    emit();
  };
}

export function topModal(): ModalEntry | undefined {
  return entries.at(-1);
}

export function modalLayer(entry: ModalEntry): number {
  const index = entries.indexOf(entry);
  return 1000 + Math.max(index, 0);
}

export function subscribeModals(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}
