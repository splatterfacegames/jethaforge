import { forwardRef, useCallback, useEffect, useId, useRef, useState, type ButtonHTMLAttributes, type HTMLAttributes, type InputHTMLAttributes, type ReactNode, type SelectHTMLAttributes, type TextareaHTMLAttributes } from "react";
import "./controls.css";

const cx = (...values: (string | false | undefined)[]) => values.filter(Boolean).join(" ");
const describedBy = (external: string | undefined, internal: string | undefined) => [external, internal].filter(Boolean).join(" ") || undefined;

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: "primary" | "secondary" | "outline" | "ghost" | "danger" | "success";
  size?: "xs" | "sm" | "md" | "lg" | "xl";
  leftIcon?: ReactNode;
  rightIcon?: ReactNode;
  loading?: boolean;
  fullWidth?: boolean;
  /** Show children as the icon, or use children as a hidden label with explicit icon props. */
  iconOnly?: boolean;
}

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button({ variant = "primary", size = "md", leftIcon, rightIcon, loading = false, fullWidth, iconOnly, disabled, className, children, ...props }, ref) {
  return <button {...props} ref={ref} disabled={disabled || loading} aria-busy={loading || props["aria-busy"]} className={cx("atelier-button", fullWidth && "atelier-control-full", iconOnly && "atelier-button-icon-only", className)} data-variant={variant} data-size={size}>
    {loading ? <span className="atelier-control-spinner" aria-hidden="true" /> : leftIcon && <span className="atelier-control-icon" aria-hidden="true">{leftIcon}</span>}
    {children != null && <span className={iconOnly && (leftIcon || rightIcon || loading) ? "atelier-control-sr-only" : "atelier-button-label"}>{children}</span>}
    {!loading && rightIcon && <span className="atelier-control-icon" aria-hidden="true">{rightIcon}</span>}
  </button>;
});

export interface ButtonGroupProps extends HTMLAttributes<HTMLDivElement> {}
export const ButtonGroup = forwardRef<HTMLDivElement, ButtonGroupProps>(function ButtonGroup({ className, ...props }, ref) {
  return <div role="group" {...props} ref={ref} className={cx("atelier-button-group", className)} />;
});

interface FieldProps {
  variant?: "default" | "filled" | "outline";
  size?: "sm" | "md" | "lg";
  state?: "error" | "success" | "warning" | "default";
  label?: string;
  helperText?: string;
  errorMessage?: string;
  fullWidth?: boolean;
  containerClassName?: string;
}
export interface InputProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "size">, FieldProps { leftIcon?: ReactNode; rightIcon?: ReactNode }
export interface TextareaProps extends TextareaHTMLAttributes<HTMLTextAreaElement>, FieldProps {}

function Field({ id, label, message, state, fullWidth, className, children }: { id: string; label?: string | undefined; message?: string | undefined; state?: string | undefined; fullWidth?: boolean | undefined; className?: string | undefined; children: ReactNode }) {
  return <div className={cx("atelier-field", fullWidth && "atelier-control-full", className)} data-state={state}>
    {label && <label className="atelier-field-label" htmlFor={id}>{label}</label>}
    {children}
    {message && <p className="atelier-field-message" id={`${id}-helper`}>{message}</p>}
  </div>;
}

export const Input = forwardRef<HTMLInputElement, InputProps>(function Input({ variant = "default", size = "md", state = "default", label, helperText, errorMessage, leftIcon, rightIcon, fullWidth, containerClassName, className, id, ...props }, ref) {
  const generatedId = useId();
  const inputId = id ?? generatedId;
  const invalid = !!errorMessage || state === "error";
  const message = errorMessage ?? helperText;
  return <Field id={inputId} label={label} message={message} state={invalid ? "error" : state} fullWidth={fullWidth} className={containerClassName}>
    <div className="atelier-field-input-wrap">
      {leftIcon && <span className="atelier-field-icon" data-side="left" aria-hidden="true">{leftIcon}</span>}
      <input {...props} ref={ref} id={inputId} className={cx("atelier-input", className)} data-variant={variant} data-size={size} data-left-icon={!!leftIcon || undefined} data-right-icon={!!rightIcon || undefined} aria-invalid={invalid || props["aria-invalid"]} aria-describedby={describedBy(props["aria-describedby"], message ? `${inputId}-helper` : undefined)} />
      {rightIcon && <span className="atelier-field-icon" data-side="right" aria-hidden="true">{rightIcon}</span>}
    </div>
  </Field>;
});

export const Textarea = forwardRef<HTMLTextAreaElement, TextareaProps>(function Textarea({ variant = "default", size = "md", state = "default", label, helperText, errorMessage, fullWidth, containerClassName, className, id, rows = 3, ...props }, ref) {
  const generatedId = useId();
  const inputId = id ?? generatedId;
  const invalid = !!errorMessage || state === "error";
  const message = errorMessage ?? helperText;
  return <Field id={inputId} label={label} message={message} state={invalid ? "error" : state} fullWidth={fullWidth} className={containerClassName}>
    <textarea {...props} rows={rows} ref={ref} id={inputId} className={cx("atelier-input", "atelier-textarea", className)} data-variant={variant} data-size={size} aria-invalid={invalid || props["aria-invalid"]} aria-describedby={describedBy(props["aria-describedby"], message ? `${inputId}-helper` : undefined)} />
  </Field>;
});

export interface SelectOption { value: string; label: string; disabled?: boolean | undefined; /** Native options display text only. */ icon?: ReactNode }
export interface SelectProps extends Omit<SelectHTMLAttributes<HTMLSelectElement>, "size" | "onChange" | "value" | "defaultValue">, FieldProps {
  options: readonly SelectOption[];
  value?: string | string[];
  defaultValue?: string | string[];
  onChange?: (value: string | string[]) => void;
  placeholder?: string;
  searchable?: boolean;
}
export const Select = forwardRef<HTMLSelectElement, SelectProps>(function Select({ options, value, defaultValue, onChange, placeholder = "Select an option", searchable, multiple, variant = "default", size = "md", state = "default", label, helperText, errorMessage, fullWidth, containerClassName, className, id, ...props }, ref) {
  const generatedId = useId();
  const inputId = id ?? generatedId;
  const [query, setQuery] = useState("");
  const [localValue, setLocalValue] = useState<string | string[]>(defaultValue ?? (multiple ? [] : ""));
  const selected = value ?? localValue;
  const selectedValues = new Set(Array.isArray(selected) ? selected : [selected]);
  const invalid = !!errorMessage || state === "error";
  const message = errorMessage ?? helperText;
  return <Field id={inputId} label={label} message={message} state={invalid ? "error" : state} fullWidth={fullWidth} className={containerClassName}>
    {searchable && <input type="search" className="atelier-input atelier-select-search" aria-label={`Search ${label ?? props["aria-label"] ?? "options"}`} aria-controls={inputId} disabled={props.disabled} value={query} onChange={event => setQuery(event.target.value)} />}
    <select {...props} ref={ref} id={inputId} multiple={multiple} value={selected} onChange={event => {
      const next = multiple ? Array.from(event.currentTarget.selectedOptions, option => option.value) : event.currentTarget.value;
      setLocalValue(next);
      onChange?.(next);
    }} className={cx("atelier-input", className)} data-size={size} data-variant={variant} aria-invalid={invalid || props["aria-invalid"]} aria-describedby={describedBy(props["aria-describedby"], message ? `${inputId}-helper` : undefined)}>
      {!multiple && <option value="" disabled>{placeholder}</option>}
      {options.filter(option => selectedValues.has(option.value) || option.label.toLocaleLowerCase().includes(query.toLocaleLowerCase())).map(option => <option key={option.value} value={option.value} disabled={option.disabled}>{option.label}</option>)}
    </select>
  </Field>;
});

export interface SwitchProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "type" | "size"> {
  label?: ReactNode;
  description?: string;
  size?: "sm" | "md" | "lg";
  error?: boolean;
  containerClassName?: string;
}
export interface CheckboxProps extends SwitchProps { indeterminate?: boolean }

const Toggle = forwardRef<HTMLInputElement, CheckboxProps & { switchControl?: boolean }>(function Toggle({ label, description, size = "md", error, containerClassName, className, id, indeterminate = false, switchControl, ...props }, ref) {
  const generatedId = useId();
  const inputId = id ?? generatedId;
  const inputRef = useRef<HTMLInputElement | null>(null);
  const attachRef = useCallback((node: HTMLInputElement | null) => {
    inputRef.current = node;
    if (typeof ref === "function") ref(node);
    else if (ref) ref.current = node;
  }, [ref]);
  useEffect(() => { if (inputRef.current) inputRef.current.indeterminate = indeterminate; }, [indeterminate]);
  return <div className={cx("atelier-toggle-field", containerClassName)} data-state={error ? "error" : undefined} data-disabled={props.disabled || undefined}>
    <input {...props} ref={attachRef} type="checkbox" role={switchControl ? "switch" : props.role} id={inputId} className={cx("atelier-toggle", switchControl && "atelier-switch", className)} data-size={size} aria-invalid={error || props["aria-invalid"]} aria-describedby={describedBy(props["aria-describedby"], description ? `${inputId}-description` : undefined)} />
    {(label || description) && <div>{label && <label className="atelier-field-label" htmlFor={inputId}>{label}</label>}{description && <p className="atelier-toggle-description" id={`${inputId}-description`}>{description}</p>}</div>}
  </div>;
});
export const Checkbox = forwardRef<HTMLInputElement, CheckboxProps>(function Checkbox(props, ref) { return <Toggle {...props} ref={ref} />; });
export const Switch = forwardRef<HTMLInputElement, SwitchProps>(function Switch(props, ref) { return <Toggle {...props} ref={ref} switchControl />; });
