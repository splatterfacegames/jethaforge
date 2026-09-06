/** Serializable values supported by the shared settings UI. */
export type SettingValue = boolean | string | number;
export type SettingDraft = Record<string, boolean | string>;
export type SettingScope = "device" | "operator" | "project" | "document";

interface SettingFieldBase<T extends SettingValue> {
  id: string;
  label: string;
  description?: string;
  defaultValue: T;
  scope: SettingScope;
}

export interface BooleanSettingField extends SettingFieldBase<boolean> {
  type: "boolean";
}

export interface TextSettingField extends SettingFieldBase<string> {
  type: "text";
  placeholder?: string;
}

export interface NumberSettingField extends SettingFieldBase<number> {
  type: "number";
  min: number;
  max: number;
  step?: number;
}

export interface EnumSettingField extends SettingFieldBase<string> {
  type: "enum";
  choices: readonly { value: string; label: string }[];
}

export type SettingFieldDefinition = BooleanSettingField | TextSettingField | NumberSettingField | EnumSettingField;

export interface SettingsCategory {
  id: string;
  label: string;
  description?: string;
  fields: readonly SettingFieldDefinition[];
}

export interface PreferenceReadResult {
  values: Record<string, SettingValue>;
  error?: Error;
}

export interface PreferenceWriteResult {
  ok: boolean;
  error?: Error;
}

/** Versioned storage for device and operator preferences only. */
export interface PreferenceAdapter {
  read(appId: string, version: number): Promise<PreferenceReadResult>;
  write(appId: string, version: number, values: Record<string, SettingValue>): Promise<PreferenceWriteResult>;
}

export type SettingsSemanticSaveHandler = (values: {
  project: Record<string, SettingValue>;
  document: Record<string, SettingValue>;
}) => void | Promise<void>;

/** Lets a host immediately reflect a settings value such as its selected theme. */
export interface SettingsAppearanceBinding {
  fieldId: string;
  onValueChange(value: string) : void;
}

export interface SettingsRegistration {
  /** Stable namespace. Values are stored under this ID and never under a global key. */
  appId: string;
  version: number;
  categories: readonly SettingsCategory[];
  preferenceAdapter?: PreferenceAdapter;
  /** Required when the registration includes project or document fields that should be saved. */
  onSave?: SettingsSemanticSaveHandler;
  appearance?: SettingsAppearanceBinding;
}

function preferenceKey(appId: string, version: number) {
  return `tools-frontend:settings:${appId}:v${version}`;
}

function isRecord(value: unknown): value is Record<string, SettingValue> {
  if (value === null || typeof value !== "object" || Array.isArray(value)) return false;
  return Object.values(value).every((item) => typeof item === "string" || typeof item === "number" || typeof item === "boolean");
}

/** Creates a browser adapter with failures reported to the caller instead of being swallowed. */
export function createBrowserPreferenceAdapter(storage?: Storage): PreferenceAdapter {
  const resolveStorage = () => {
    if (storage) return storage;
    if (typeof window === "undefined") return undefined;
    return window.localStorage;
  };
  return {
    async read(appId, version) {
      try {
        const browserStorage = resolveStorage();
        if (!browserStorage) return { values: {}, error: new Error("Browser preference storage is unavailable.") };
        const raw = browserStorage.getItem(preferenceKey(appId, version));
        if (raw === null) return { values: {} };
        const parsed: unknown = JSON.parse(raw);
        if (!isRecord(parsed)) return { values: {}, error: new Error("Stored preferences have an invalid format.") };
        return { values: parsed };
      } catch (cause) {
        return { values: {}, error: cause instanceof Error ? cause : new Error("Could not read preferences.") };
      }
    },
    async write(appId, version, values) {
      try {
        const browserStorage = resolveStorage();
        if (!browserStorage) throw new Error("Browser preference storage is unavailable.");
        browserStorage.setItem(preferenceKey(appId, version), JSON.stringify(values));
        return { ok: true };
      } catch (cause) {
        return { ok: false, error: cause instanceof Error ? cause : new Error("Could not write preferences.") };
      }
    },
  };
}

/** In-memory, versioned storage for tests, SSR, and headless consumers. */
export function createMemoryPreferenceAdapter(storage = new Map<string, string>()): PreferenceAdapter {
  return {
    async read(appId, version) {
      try {
        const raw = storage.get(preferenceKey(appId, version));
        if (raw === undefined) return { values: {} };
        const parsed: unknown = JSON.parse(raw);
        if (!isRecord(parsed)) return { values: {}, error: new Error("Stored preferences have an invalid format.") };
        return { values: parsed };
      } catch (cause) {
        return { values: {}, error: cause instanceof Error ? cause : new Error("Could not read preferences.") };
      }
    },
    async write(appId, version, values) {
      try {
        storage.set(preferenceKey(appId, version), JSON.stringify(values));
        return { ok: true };
      } catch (cause) {
        return { ok: false, error: cause instanceof Error ? cause : new Error("Could not write preferences.") };
      }
    },
  };
}

export function allSettingFields(registration: SettingsRegistration) {
  return registration.categories.flatMap((category) => category.fields);
}

export function defaultSettingsDraft(registration: SettingsRegistration): SettingDraft {
  return Object.fromEntries(allSettingFields(registration).map((field) => [field.id, field.type === "boolean" ? field.defaultValue : String(field.defaultValue)]));
}

function toStoredValue(field: SettingFieldDefinition, draftValue: boolean | string): SettingValue | undefined {
  if (field.type === "boolean") return typeof draftValue === "boolean" ? draftValue : undefined;
  if (field.type === "number") {
    if (typeof draftValue !== "string" || !draftValue.trim()) return undefined;
    const value = Number(draftValue);
    return Number.isFinite(value) ? value : undefined;
  }
  return typeof draftValue === "string" ? draftValue : undefined;
}

export function validateSettingsDraft(registration: SettingsRegistration, draft: SettingDraft) {
  const errors: Record<string, string> = {};
  const values: Record<string, SettingValue> = {};
  for (const field of allSettingFields(registration)) {
    const value = toStoredValue(field, draft[field.id]);
    if (value === undefined) {
      errors[field.id] = field.type === "number" ? "Enter a finite number." : "Enter a value.";
      continue;
    }
    if (field.type === "number" && typeof value === "number") {
      if (value < field.min) errors[field.id] = `Must be at least ${field.min}.`;
      if (value > field.max) errors[field.id] = `Must be at most ${field.max}.`;
    }
    if (field.type === "enum" && !field.choices.some((choice) => choice.value === value)) errors[field.id] = "Choose a listed option.";
    values[field.id] = value;
  }
  return { values, errors };
}

export async function loadSettingsDraft(registration: SettingsRegistration): Promise<SettingDraft> {
  const defaults = defaultSettingsDraft(registration);
  if (!registration.preferenceAdapter) return defaults;
  const result = await registration.preferenceAdapter.read(registration.appId, registration.version);
  const fields = new Map(allSettingFields(registration).map((field) => [field.id, field]));
  for (const [id, value] of Object.entries(result.values)) {
    const field = fields.get(id);
    if (field && (field.scope === "device" || field.scope === "operator")) defaults[id] = field.type === "boolean" ? Boolean(value) : String(value);
  }
  return defaults;
}

/** Loads a draft while preserving an adapter read error for a visible, retryable UI state. */
export async function loadSettingsDraftResult(registration: SettingsRegistration): Promise<{ draft: SettingDraft; error?: Error }> {
  const defaults = defaultSettingsDraft(registration);
  if (!registration.preferenceAdapter) return { draft: defaults };
  const result = await registration.preferenceAdapter.read(registration.appId, registration.version);
  const fields = new Map(allSettingFields(registration).map((field) => [field.id, field]));
  for (const [id, value] of Object.entries(result.values)) {
    const field = fields.get(id);
    if (field && (field.scope === "device" || field.scope === "operator")) defaults[id] = field.type === "boolean" ? Boolean(value) : String(value);
  }
  return { draft: defaults, error: result.error };
}

export type SettingsSaveResult = { ok: true; values: Record<string, SettingValue> } | { ok: false; errors?: Record<string, string>; error?: Error };

export async function saveSettingsDraft(registration: SettingsRegistration, draft: SettingDraft): Promise<SettingsSaveResult> {
  const { values, errors } = validateSettingsDraft(registration, draft);
  if (Object.keys(errors).length) return { ok: false, errors };
  const fields = new Map(allSettingFields(registration).map((field) => [field.id, field]));
  const preferences: Record<string, SettingValue> = {};
  const project: Record<string, SettingValue> = {};
  const document: Record<string, SettingValue> = {};
  for (const [id, value] of Object.entries(values)) {
    const scope = fields.get(id)?.scope;
    if (scope === "device" || scope === "operator") preferences[id] = value;
    if (scope === "project") project[id] = value;
    if (scope === "document") document[id] = value;
  }
  if (Object.keys(preferences).length && !registration.preferenceAdapter) return { ok: false, error: new Error("A preference adapter is required for device or operator settings.") };
  if (Object.keys(preferences).length && registration.preferenceAdapter) {
    const result = await registration.preferenceAdapter.write(registration.appId, registration.version, preferences);
    if (!result.ok) return { ok: false, error: result.error ?? new Error("Could not save preferences.") };
  }
  if ((Object.keys(project).length || Object.keys(document).length) && !registration.onSave) return { ok: false, error: new Error("A semantic save handler is required for project or document settings.") };
  try {
    if (Object.keys(project).length || Object.keys(document).length) await registration.onSave?.({ project, document });
    return { ok: true, values };
  } catch (cause) {
    return { ok: false, error: cause instanceof Error ? cause : new Error("Could not save settings.") };
  }
}
