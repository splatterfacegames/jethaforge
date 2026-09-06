import { describe, expect, it, vi } from "vitest";
import {
  modalLayer,
  registerModal,
  subscribeModals,
  topModal,
  type ModalEntry,
} from "./modalStack";

function entry(parent: ModalEntry | null = null): ModalEntry {
  return { parent, dialog: document.createElement("div") };
}

describe("logical modal stack", () => {
  it("keeps nested entries together while preserving later unrelated order", () => {
    const outer = entry();
    const inner = entry(outer);
    const laterUnrelated = entry();
    const unregisterInner = registerModal(inner);
    const unregisterOuter = registerModal(outer);

    try {
      expect(topModal()).toBe(inner);
      expect(modalLayer(outer)).toBe(1000);
      expect(modalLayer(inner)).toBe(1001);

      const unregisterLater = registerModal(laterUnrelated);
      try {
        expect(topModal()).toBe(laterUnrelated);
        expect(modalLayer(laterUnrelated)).toBe(1002);
      } finally {
        unregisterLater();
        unregisterLater();
      }

      expect(topModal()).toBe(inner);
      unregisterInner();
      unregisterInner();
      expect(topModal()).toBe(outer);
    } finally {
      unregisterInner();
      unregisterOuter();
      unregisterOuter();
    }

    expect(topModal()).toBeUndefined();
  });

  it("notifies on effective mutations and makes registration cleanup idempotent", () => {
    const listener = vi.fn();
    const unsubscribe = subscribeModals(listener);
    const modal = entry();

    try {
      const unregister = registerModal(modal);
      expect(listener).toHaveBeenCalledTimes(1);
      expect(modalLayer(modal)).toBe(1000);

      const duplicateUnregister = registerModal(modal);
      expect(listener).toHaveBeenCalledTimes(1);
      expect(modalLayer(modal)).toBe(1000);

      duplicateUnregister();
      expect(topModal()).toBe(modal);
      expect(listener).toHaveBeenCalledTimes(1);

      unregister();
      expect(listener).toHaveBeenCalledTimes(2);
      expect(topModal()).toBeUndefined();

      unregister();
      expect(listener).toHaveBeenCalledTimes(2);
    } finally {
      unsubscribe();
    }
  });
});
