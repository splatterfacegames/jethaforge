import { useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  defaultSettingsDraft,
  loadSettingsDraftResult,
  saveSettingsDraft,
  type SettingDraft,
  type SettingFieldDefinition,
  type SettingsRegistration,
} from "./settings";

/** An app-owned editor, kept outside the serializable settings registration. */
export interface SettingsExtensionSection {
  /** Unique among extension sections; may overlap a schema category ID. */
  readonly id: string;
  readonly label: string;
  readonly description?: string;
  /**
   * Mounted only while selected. Keep drafts in app state if they must survive navigation.
   * The app owns validation and persistence, including credentials. The shared Save,
   * Cancel, and Restore defaults actions apply only to registered schema fields.
   */
  readonly content: ReactNode;
}

export interface SettingsScreenProps {
  registration: SettingsRegistration;
  open: boolean;
  onOpenChange(open: boolean): void;
  /** Values supplied by an app before any persisted device/operator preferences are loaded. */
  initialValues?: Partial<SettingDraft>;
  /** App-owned editors shown after registered categories, searchable by label/description. */
  extensionSections?: readonly SettingsExtensionSection[];
}

function matches(field: { label: string; description?: string }, query: string) {
  const needle = query.trim().toLocaleLowerCase();
  return !needle || [field.label, field.description ?? ""].some((value) => value.toLocaleLowerCase().includes(needle));
}

function mergeDraft(base: SettingDraft, initialValues?: Partial<SettingDraft>): SettingDraft {
  return Object.assign({}, base, initialValues) as SettingDraft;
}

export function SettingsScreen({ registration, open, onOpenChange, initialValues, extensionSections = [] }: SettingsScreenProps) {
  const fieldDefaults = useMemo(() => defaultSettingsDraft(registration), [registration]);
  const initialDraft = useMemo(() => mergeDraft(fieldDefaults, initialValues), [fieldDefaults, initialValues]);
  const [draft, setDraft] = useState<SettingDraft>(initialDraft);
  const [query, setQuery] = useState("");
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [saveError, setSaveError] = useState<string>();
  const [saving, setSaving] = useState(false);
  const [activeCategory, setActiveCategory] = useState(`schema:${registration.categories[0]?.id ?? ""}`);
  const dialogRef = useRef<HTMLElement>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  const restoreFocusRef = useRef<HTMLElement | null>(null);
  const appearanceBaselineRef = useRef<string | undefined>(undefined);
  const appearancePreviewedRef = useRef(false);
  const wasOpen = useRef(false);
  const dirty = useRef(false);

  const appearanceValue = (source: SettingDraft) => {
    const id = registration.appearance?.fieldId;
    return id && typeof source[id] === "string" ? source[id] : undefined;
  };
  const restoreAppearance = () => {
    if (appearancePreviewedRef.current && appearanceBaselineRef.current !== undefined) registration.appearance?.onValueChange(appearanceBaselineRef.current);
    appearancePreviewedRef.current = false;
  };
  const restoreFocus = () => {
    const opener = restoreFocusRef.current;
    queueMicrotask(() => opener?.focus());
  };
  useLayoutEffect(() => {
    if (!open) {
      wasOpen.current = false;
      return;
    }
    if (wasOpen.current) return;
    wasOpen.current = true;
    dirty.current = false;
    appearanceBaselineRef.current = appearanceValue(initialDraft);
    appearancePreviewedRef.current = false;
    restoreFocusRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setDraft(initialDraft);
    setErrors({});
    setSaveError(undefined);
    setQuery("");
    setActiveCategory(`schema:${registration.categories[0]?.id ?? ""}`);
    searchRef.current?.focus();
    let live = true;
    void loadSettingsDraftResult(registration).then((loaded) => {
      if (live && !dirty.current) {
        const loadedDraft = mergeDraft(loaded.draft, initialValues);
        setDraft(loadedDraft);
        appearanceBaselineRef.current = appearanceValue(loadedDraft);
      }
      if (live && loaded.error) setSaveError(loaded.error.message);
    });
    return () => { live = false; };
  }, [open, registration, initialDraft, initialValues]);

  if (!open) return null;
  const visibleCategories = [
    ...registration.categories
      .filter((category) => category.fields.some((field) => matches(field, query)))
      .map((category) => ({ ...category, key: `schema:${category.id}`, content: null as ReactNode })),
    ...extensionSections
      .filter((section) => matches(section, query))
      .map((section) => ({ ...section, key: `extension:${section.id}`, fields: [] as readonly SettingFieldDefinition[] })),
  ];
  const selectedCategory = visibleCategories.find((category) => category.key === activeCategory) ?? visibleCategories[0];
  const setValue = (field: SettingFieldDefinition, value: boolean | string) => {
    dirty.current = true;
    setErrors((current) => { const { [field.id]: _removed, ...remaining } = current; return remaining; });
    setSaveError(undefined);
    setDraft((current) => ({ ...current, [field.id]: value }));
    if (registration.appearance?.fieldId === field.id && typeof value === "string") {
      appearancePreviewedRef.current = true;
      registration.appearance.onValueChange(value);
    }
  };
  const cancel = () => {
    restoreAppearance();
    setDraft(initialDraft);
    setErrors({});
    setSaveError(undefined);
    onOpenChange(false);
    restoreFocus();
  };
  const save = async () => {
    setSaving(true);
    setSaveError(undefined);
    const result = await saveSettingsDraft(registration, draft);
    setSaving(false);
    if (!result.ok) {
      setErrors(result.errors ?? {});
      setSaveError(result.error?.message);
      return;
    }
    onOpenChange(false);
    restoreFocus();
  };
  const reset = () => {
    dirty.current = true;
    setDraft(fieldDefaults);
    setErrors({});
    setSaveError(undefined);
    const appearanceDefault = appearanceValue(fieldDefaults);
    if (appearanceDefault !== undefined) {
      appearancePreviewedRef.current = true;
      registration.appearance?.onValueChange(appearanceDefault);
    }
  };
  const trapFocus = (event: React.KeyboardEvent<HTMLElement>) => {
    if (event.key !== "Tab") return;
    const focusable = Array.from(dialogRef.current?.querySelectorAll<HTMLElement>("button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex='-1'])") ?? [])
      .filter((element) => !element.hasAttribute("hidden"));
    if (!focusable.length) return;
    const index = focusable.indexOf(document.activeElement as HTMLElement);
    const next = event.shiftKey ? (index <= 0 ? focusable.length - 1 : index - 1) : (index === focusable.length - 1 ? 0 : index + 1);
    event.preventDefault();
    focusable[next]?.focus();
  };

  return (
    <div className="atelier-settings-backdrop" onMouseDown={cancel}>
      <section ref={dialogRef} className="atelier-settings" role="dialog" aria-modal="true" aria-label="Settings" onMouseDown={(event) => event.stopPropagation()} onKeyDown={(event) => {
        if (event.key === "Escape" && !event.defaultPrevented && !event.nativeEvent.isComposing && event.nativeEvent.keyCode !== 229) {
          event.preventDefault();
          event.stopPropagation();
          cancel();
        }
        trapFocus(event);
      }}>
        <header className="atelier-settings__header"><h2>Settings</h2><input ref={searchRef} role="searchbox" aria-label="Search settings" placeholder="Search settings" value={query} onChange={(event) => setQuery(event.target.value)} /></header>
        <div className="atelier-settings__content">
          <nav className="atelier-settings__categories" aria-label="Settings categories">
            {visibleCategories.map((category) => <button key={category.key} type="button" aria-pressed={selectedCategory?.key === category.key} onClick={() => setActiveCategory(category.key)}>{category.label}</button>)}
          </nav>
          <div className="atelier-settings__fields">
            {selectedCategory ? <div key={selectedCategory.key}><h3>{selectedCategory.label}</h3>{selectedCategory.description ? <p>{selectedCategory.description}</p> : null}
              {selectedCategory.content}
              {selectedCategory.fields.filter((field) => matches(field, query)).map((field) => <SettingField key={field.id} field={field} value={draft[field.id]} error={errors[field.id]} onChange={setValue} />)}</div> : <p>No settings match “{query}”.</p>}
            {saveError ? <p className="atelier-settings__error" role="alert">{saveError}</p> : null}
          </div>
        </div>
        <footer className="atelier-settings__footer"><button type="button" onClick={reset}>Restore defaults</button><span /><button type="button" onClick={cancel}>Cancel</button><button type="button" onClick={() => void save()} disabled={saving}>{saving ? "Saving…" : "Save"}</button></footer>
      </section>
    </div>
  );
}

function SettingField({ field, value, error, onChange }: { field: SettingFieldDefinition; value: boolean | string | undefined; error?: string; onChange(field: SettingFieldDefinition, value: boolean | string): void }) {
  const descriptionId = field.description || error ? `${field.id}-help` : undefined;
  return <div className="atelier-setting-field">
    {field.type === "boolean" ? <label><input type="checkbox" checked={value === true} onChange={(event) => onChange(field, event.target.checked)} /> {field.label}</label> : <label htmlFor={`setting-${field.id}`}>{field.label}</label>}
    {field.type === "text" ? <input id={`setting-${field.id}`} type="text" value={typeof value === "string" ? value : ""} placeholder={field.placeholder} aria-describedby={descriptionId} aria-invalid={Boolean(error) || undefined} onChange={(event) => onChange(field, event.target.value)} /> : null}
    {field.type === "number" ? <input id={`setting-${field.id}`} type="number" value={typeof value === "string" ? value : ""} min={field.min} max={field.max} step={field.step} aria-describedby={descriptionId} aria-invalid={Boolean(error) || undefined} onChange={(event) => onChange(field, event.target.value)} /> : null}
    {field.type === "enum" ? <select id={`setting-${field.id}`} value={typeof value === "string" ? value : ""} aria-describedby={descriptionId} aria-invalid={Boolean(error) || undefined} onChange={(event) => onChange(field, event.target.value)}>{field.choices.map((choice) => <option key={choice.value} value={choice.value}>{choice.label}</option>)}</select> : null}
    {field.description || error ? <small id={descriptionId} className={error ? "atelier-settings__error" : undefined}>{error ?? field.description}</small> : null}
  </div>;
}
