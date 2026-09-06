import { describe, expect, it, vi } from "vitest";
import {
  createBrowserPreferenceAdapter,
  createMemoryPreferenceAdapter,
  loadSettingsDraft,
  saveSettingsDraft,
  type SettingsRegistration,
} from "./settings";

const fields: SettingsRegistration["categories"] = [{
  id: "general",
  label: "General",
  fields: [
    { id: "density", label: "Density", type: "number", defaultValue: 2, min: 1, max: 3, scope: "device" },
    { id: "name", label: "Name", type: "text", defaultValue: "Draft", scope: "project" },
    { id: "caption", label: "Caption", type: "text", defaultValue: "Untitled", scope: "document" },
  ],
}];

describe("settings persistence", () => {
  it("rejects blank numeric drafts even when zero is within the range", async () => {
    const config: SettingsRegistration = { appId: "numeric", version: 1, categories: [{ id: "general", label: "General", fields: [{ id: "length", label: "Length", type: "number", defaultValue: 0, min: 0, max: 10, scope: "project" }] }], onSave: vi.fn() };

    const result = await saveSettingsDraft(config, { length: " " });

    expect(result).toMatchObject({ ok: false, errors: { length: "Enter a finite number." } });
  });

  it("returns adapter errors when a browser blocks the localStorage getter", async () => {
    const storage = vi.spyOn(window, "localStorage", "get").mockImplementation(() => { throw new DOMException("Blocked", "SecurityError"); });

    const adapter = createBrowserPreferenceAdapter();
    await expect(adapter.read("blocked", 1)).resolves.toMatchObject({ values: {}, error: expect.any(Error) });
    await expect(adapter.write("blocked", 1, { density: 1 })).resolves.toMatchObject({ ok: false, error: expect.any(Error) });
    storage.mockRestore();
  });

  it("keeps device preferences separate for each app namespace across adapter recreation", async () => {
    const storage = new Map<string, string>();
    const first = createMemoryPreferenceAdapter(storage);
    await first.write("alpha", 1, { density: 3 });
    await first.write("beta", 1, { density: 1 });
    const second = createMemoryPreferenceAdapter(storage);

    expect(await second.read("alpha", 1)).toMatchObject({ values: { density: 3 } });
    expect(await second.read("beta", 1)).toMatchObject({ values: { density: 1 } });
  });

  it("sends project and document values to the semantic handler instead of the preference adapter", async () => {
    const adapter = createMemoryPreferenceAdapter();
    const write = vi.spyOn(adapter, "write");
    const semanticSave = vi.fn();
    const config: SettingsRegistration = { appId: "sample", version: 1, preferenceAdapter: adapter, categories: fields, onSave: semanticSave };
    const draft = await loadSettingsDraft(config);

    const result = await saveSettingsDraft(config, { ...draft, density: "3", name: "Project name", caption: "Document caption" });

    expect(result.ok).toBe(true);
    expect(write).toHaveBeenCalledWith("sample", 1, { density: 3 });
    expect(semanticSave).toHaveBeenCalledWith({ project: { name: "Project name" }, document: { caption: "Document caption" } });
  });
});
