import { useEffect, useRef, useState } from "react";

export interface HotboxPoint { x: number; y: number; }
/** One press owns its context through release; layout is never mutated by maximization. */
export function useSpaceHotbox({ viewportId, point, delay = 250, toggle }: { viewportId: string | null; point: HotboxPoint; delay?: number; toggle: (id: string) => void }) {
  const [hotbox, setHotbox] = useState<HotboxPoint | null>(null);
  const latest = useRef({ viewportId, point, delay, toggle });
  latest.current = { viewportId, point, delay, toggle };
  useEffect(() => {
    let composing = false;
    let press: { id: string; held: boolean; timer: ReturnType<typeof setTimeout>; focus: HTMLElement | null } | null = null;
    const close = (restore = true) => {
      if (!press) return;
      clearTimeout(press.timer);
      const focus = press.focus;
      const held = press.held;
      press = null;
      setHotbox(null);
      if (restore && held && focus?.isConnected) focus.focus({ preventScroll: true });
    };
    const blocked = (target: EventTarget | null) => target instanceof Element && Boolean(target.closest('input,textarea,select,button,[contenteditable]:not([contenteditable="false"]),[role="textbox"],[role="dialog"],[role="menu"],[role="menubar"]'));
    const down = (event: KeyboardEvent) => {
      if (event.key === "Escape") { close(); return; }
      if (event.code !== "Space" && event.key !== " ") return;
      if (press) { event.preventDefault(); return; }
      if (event.repeat || event.isComposing || composing || event.ctrlKey || event.altKey || event.metaKey || event.shiftKey || !latest.current.viewportId || blocked(event.target) || blocked(document.activeElement) || document.querySelector('[role="dialog"], [role="menu"]')) return;
      event.preventDefault();
      const { viewportId: id, point, delay } = latest.current;
      const focus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      const timer = setTimeout(() => {
        if (!press) return;
        press.held = true;
        setHotbox({ x: Math.max(8, Math.min(point.x - 150, window.innerWidth - 420)), y: Math.max(8, Math.min(point.y - 45, window.innerHeight - 340)) });
      }, Number.isFinite(delay) ? Math.max(100, Math.min(2000, delay)) : 250);
      press = { id: id!, held: false, timer, focus };
    };
    const up = (event: KeyboardEvent) => {
      if ((event.code !== "Space" && event.key !== " ") || !press) return;
      event.preventDefault();
      const { held, id } = press;
      close();
      if (!held && !composing && !event.isComposing) latest.current.toggle(id);
    };
    const compositionStart = () => { composing = true; close(); };
    const compositionEnd = () => { composing = false; };
    const blur = () => close(false);
    document.addEventListener("keydown", down, true);
    document.addEventListener("keyup", up, true);
    document.addEventListener("compositionstart", compositionStart);
    document.addEventListener("compositionend", compositionEnd);
    window.addEventListener("blur", blur);
    return () => {
      if (press) clearTimeout(press.timer);
      document.removeEventListener("keydown", down, true);
      document.removeEventListener("keyup", up, true);
      document.removeEventListener("compositionstart", compositionStart);
      document.removeEventListener("compositionend", compositionEnd);
      window.removeEventListener("blur", blur);
    };
  }, []);
  return hotbox;
}
