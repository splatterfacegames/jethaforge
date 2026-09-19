/**
 * Toast Component & Toast Manager
 *
 * A notification system with multiple toast types and auto-dismiss.
 * Uses a singleton store pattern for easy access from anywhere.
 */

import { useEffect, useState, useRef, useCallback, createContext, useContext, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { CircleCheck, CircleAlert, TriangleAlert, Info, X } from 'lucide-react';
import './dialogs.css';

export type ToastType = 'success' | 'error' | 'warning' | 'info';

export interface ToastAction {
  label: string;
  onClick: () => void;
}

export interface Toast {
  id: string;
  type: ToastType;
  title?: string | undefined;
  message: string;
  duration?: number | undefined;
  dismissible?: boolean | undefined;
  action?: ToastAction | undefined;
  dedupeKey?: string | undefined;
  revision?: number | undefined;
}

export interface ToastOptions {
  type?: ToastType;
  title?: string;
  duration?: number;
  dismissible?: boolean;
  action?: ToastAction;
  /**
   * When non-empty, a visible toast carrying the same key is replaced by this
   * one instead of stacking, and its duration restarts. An absent or empty key
   * always appends; the key is never derived from the message text.
   */
  dedupeKey?: string;
}

// Toast Context for provider pattern
interface ToastContextValue {
  toasts: Toast[];
  addToast: (message: string, options?: ToastOptions) => string;
  removeToast: (id: string) => void;
  clearToasts: () => void;
}

const ToastContext = createContext<ToastContextValue | null>(null);

// Singleton store for imperative API
const providers: ToastContextValue['addToast'][] = [];

/**
 * Imperative toast API - can be called from anywhere
 */
export const toast = {
  show: (message: string, options?: ToastOptions) => {
    const globalAddToast = providers.at(-1);
    if (globalAddToast) {
      return globalAddToast(message, options);
    }
    console.warn('Toast provider not mounted');
    return '';
  },
  success: (message: string, options?: Omit<ToastOptions, 'type'>) => {
    return toast.show(message, { ...options, type: 'success' });
  },
  error: (message: string, options?: Omit<ToastOptions, 'type'>) => {
    return toast.show(message, { ...options, type: 'error' });
  },
  warning: (message: string, options?: Omit<ToastOptions, 'type'>) => {
    return toast.show(message, { ...options, type: 'warning' });
  },
  info: (message: string, options?: Omit<ToastOptions, 'type'>) => {
    return toast.show(message, { ...options, type: 'info' });
  },
};

/**
 * Toast Provider - wrap your app with this
 */
export function ToastProvider({ children }: { children: ReactNode }) {
  const [toasts, setToasts] = useState<Toast[]>([]);

  const addToast = useCallback((message: string, options: ToastOptions = {}) => {
    const key = options.dedupeKey || undefined;
    const id = key ? `toast-key:${key}` : `toast-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`;
    const newToast: Toast = {
      id,
      type: options.type ?? 'info',
      title: options.title,
      message,
      duration: options.duration ?? 5000,
      dismissible: options.dismissible ?? true,
      action: options.action,
      dedupeKey: key,
      revision: 0,
    };

    setToasts((prev) => {
      if (key) {
        const index = prev.findIndex((t) => t.dedupeKey === key);
        if (index >= 0) {
          return prev.map((t, i) => (i === index ? { ...newToast, revision: (t.revision ?? 0) + 1 } : t));
        }
      }
      return [...prev, newToast];
    });
    return id;
  }, []);

  const removeToast = useCallback((id: string) => {
    setToasts((prev) => prev.filter((t) => t.id !== id));
  }, []);

  const clearToasts = useCallback(() => {
    setToasts([]);
  }, []);

  // Register global API
  useEffect(() => {
    providers.push(addToast);
    return () => {
      const index = providers.indexOf(addToast);
      if (index >= 0) providers.splice(index, 1);
    };
  }, [addToast]);

  return (
    <ToastContext.Provider value={{ toasts, addToast, removeToast, clearToasts }}>
      {children}
      <ToastContainer toasts={toasts} onDismiss={removeToast} />
    </ToastContext.Provider>
  );
}

/**
 * Hook to use toast context
 */
export function useToast() {
  const context = useContext(ToastContext);
  if (!context) {
    throw new Error('useToast must be used within a ToastProvider');
  }
  return context;
}

const icons = { success: CircleCheck, error: CircleAlert, warning: TriangleAlert, info: Info };

function ToastItem({
  toast: notification,
  onDismiss,
  deferred,
}: {
  toast: Toast;
  onDismiss: (id: string) => void;
  deferred: boolean;
}) {
  const [isExiting, setIsExiting] = useState(false);
  const [hovered, setHovered] = useState(false);
  const [focused, setFocused] = useState(false);
  const remaining = useRef(notification.duration ?? 0);
  const Icon = icons[notification.type];
  useEffect(() => { remaining.current = notification.duration ?? 0; }, [notification.duration, notification.revision]);
  useEffect(() => {
    if (deferred) {
      setHovered(false);
      setFocused(false);
      return;
    }
    if (!notification.duration || notification.duration <= 0 || hovered || focused || isExiting) return;
    const started = Date.now();
    const timer = setTimeout(() => setIsExiting(true), remaining.current);
    return () => {
      clearTimeout(timer);
      remaining.current = Math.max(0, remaining.current - (Date.now() - started));
    };
  }, [notification.duration, notification.revision, hovered, focused, isExiting, deferred]);
  useEffect(() => { setIsExiting(false); }, [notification.revision]);
  useEffect(() => {
    if (isExiting) {
      const timer = setTimeout(() => onDismiss(notification.id), 200);
      return () => clearTimeout(timer);
    }
  }, [isExiting, onDismiss, notification.id]);
  if (deferred) return null;
  return <div className="atelier-toast" data-type={notification.type} data-exiting={isExiting}
    onMouseEnter={() => setHovered(true)} onMouseLeave={() => setHovered(false)}
    onFocus={() => setFocused(true)} onBlur={event => { if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setFocused(false); }}
    role={notification.type === 'error' ? 'alert' : 'status'} aria-live={notification.type === 'error' ? 'assertive' : 'polite'} aria-atomic="true">
    <Icon size={20} className="atelier-toast__icon" aria-hidden="true" />
    <div className="atelier-toast__content">
      {notification.title && <p className="atelier-toast__title">{notification.title}</p>}
      <p>{notification.message}</p>
      {notification.action && <button type="button" className="atelier-toast__action" disabled={isExiting} onClick={() => {
        try {
          notification.action?.onClick();
        } finally {
          // Actions may open a modal and unmount this item before an exit timer could run.
          onDismiss(notification.id);
        }
      }}>{notification.action.label}</button>}
    </div>
    {notification.dismissible && <button type="button" className="atelier-dialog-icon-button" disabled={isExiting} onClick={() => setIsExiting(true)} aria-label="Dismiss"><X size={16} aria-hidden="true" /></button>}
  </div>;
}

function hasVisibleModal() {
  if (typeof document === 'undefined') return false;
  return Array.from(document.querySelectorAll<HTMLElement>('[aria-modal="true"]')).some(dialog => {
    if (dialog.closest('[hidden], [inert], [aria-hidden="true"]')) return false;
    for (let element: HTMLElement | null = dialog; element; element = element.parentElement) {
      const style = getComputedStyle(element);
      if (style.display === 'none' || style.visibility === 'hidden' || style.visibility === 'collapse') return false;
    }
    return true;
  });
}

function ToastContainer({ toasts, onDismiss }: { toasts: Toast[]; onDismiss: (id: string) => void }) {
  const [modalOpen, setModalOpen] = useState(hasVisibleModal);
  useEffect(() => {
    const update = () => setModalOpen(hasVisibleModal());
    update();
    const observer = new MutationObserver(update);
    observer.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ['aria-modal', 'aria-hidden', 'hidden', 'inert', 'style', 'class'] });
    return () => observer.disconnect();
  }, []);
  if (typeof document === 'undefined') return null;
  return createPortal(
    <div className="atelier-toast-container">
      {toasts.map((notification) => (
        <ToastItem
          key={notification.id}
          toast={notification}
          onDismiss={onDismiss}
          deferred={Boolean(notification.action && modalOpen)}
        />
      ))}
    </div>,
    document.body,
  );
}

export default toast;
