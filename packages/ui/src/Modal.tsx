/**
 * Modal Component
 *
 * A flexible modal/dialog component with overlay, sizes, and keyboard handling.
 * Follows accessibility best practices with focus trap and escape key handling.
 */

import { createContext, useCallback, useContext, useEffect, useId, useRef, useState, useSyncExternalStore, type MouseEvent, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { X, LoaderCircle } from 'lucide-react';
import './dialogs.css';
import { getTabbableElements } from './focus';
import { modalLayer, registerModal, subscribeModals, topModal, type ModalEntry } from './modalStack';

let bodyOverflow = '';
const ModalParentContext = createContext<ModalEntry | null>(null);

// Size configurations (max-width values in pixels)
const sizes = {
  sm: '384px',
  md: '448px',
  lg: '512px',
  xl: '576px',
  '2xl': '672px',
  '3xl': '768px',
  '4xl': '896px',
  full: '90vw',
} as const satisfies Record<string, string>;

export interface ModalProps {
  /** Whether the modal is open */
  isOpen: boolean;
  /** Callback when modal should close */
  onClose: () => void;
  /** Modal title */
  title?: ReactNode;
  /** Explicit accessible name; used when aria-labelledby and title do not provide one. */
  'aria-label'?: string;
  /** ID(s) of external element(s) that provide the accessible name. */
  'aria-labelledby'?: string;
  /** Modal content */
  children: ReactNode;
  /** Modal size */
  size?: keyof typeof sizes;
  /** Right-aligned tool drawer; shares the standard dialog focus stack. */
  placement?: 'center' | 'right';
  /** Whether to close on overlay click */
  closeOnOverlayClick?: boolean;
  /** Whether to close on Escape key */
  closeOnEscape?: boolean;
  /** Whether to show close button */
  showCloseButton?: boolean;
  /** Footer content (typically buttons) */
  footer?: ReactNode;
  /** Custom className for the modal container */
  className?: string;
  /** Custom className for the overlay */
  overlayClassName?: string;
}

/**
 * Modal component
 */
export function Modal({
  isOpen,
  onClose,
  title,
  'aria-label': ariaLabel,
  'aria-labelledby': ariaLabelledBy,
  children,
  size = 'md',
  placement = 'center',
  closeOnOverlayClick = true,
  closeOnEscape = true,
  showCloseButton = true,
  footer,
  className,
  overlayClassName,
}: ModalProps) {
  const parentEntry = useContext(ModalParentContext);
  const [entry] = useState<ModalEntry>(() => ({ parent: parentEntry, dialog: null }));
  const modalRef = useRef<HTMLDivElement>(null);
  const attachModalRef = useCallback((node: HTMLDivElement | null) => {
    modalRef.current = node;
    entry.dialog = node;
  }, [entry]);
  const layer = useSyncExternalStore(
    subscribeModals,
    () => modalLayer(entry),
    () => 1000,
  );
  const keyboardHandler = useRef<(event: KeyboardEvent) => void>(() => {});
  // Capture before children commit autofocus, and again when a mounted dialog reopens.
  const [focusOrigin, setFocusOrigin] = useState(() => ({ isOpen, element: typeof document === 'undefined' ? null : document.activeElement as HTMLElement | null }));
  if (focusOrigin.isOpen !== isOpen) {
    setFocusOrigin({ isOpen, element: typeof document === 'undefined' ? null : document.activeElement as HTMLElement | null });
  }
  const titleId = useId();
  const explicitLabelledBy = ariaLabelledBy?.trim() || undefined;
  const explicitLabel = ariaLabel?.trim() || undefined;
  const hasTitle = Boolean(title);
  const dialogLabelledBy = explicitLabelledBy ?? (!explicitLabel && hasTitle ? titleId : undefined);
  const dialogLabel = explicitLabelledBy ? undefined : (explicitLabel ?? (!hasTitle ? 'Dialog' : undefined));
  const closeOptions = useRef({ closeOnEscape, onClose });
  useEffect(() => { closeOptions.current = { closeOnEscape, onClose }; }, [closeOnEscape, onClose]);

  // Handle overlay click
  const handleOverlayClick = useCallback(
    (event: MouseEvent<HTMLDivElement>) => {
      if (topModal() === entry && closeOnOverlayClick && event.target === event.currentTarget) {
        onClose();
      }
    },
    [closeOnOverlayClick, entry, onClose]
  );

  useEffect(() => {
    const dialog = modalRef.current;
    if (!isOpen || !dialog) return;
    const previousActiveElement = focusOrigin.element;
    if (topModal() === undefined) bodyOverflow = document.body.style.overflow;
    const unregister = registerModal(entry);
    document.body.style.overflow = 'hidden';
    const isTop = () => topModal() === entry;
    const focusDialog = () => dialog.focus({ preventScroll: true });
    const handleKeyDown = (event: KeyboardEvent) => {
      if (!isTop()) return;
      // Keep window-level editor shortcuts from acting behind the dialog.
      event.stopPropagation();
      if (event.defaultPrevented || event.isComposing || event.keyCode === 229) return;
      if (event.key === 'Escape') {
        event.preventDefault();
        event.stopPropagation();
        if (closeOptions.current.closeOnEscape) closeOptions.current.onClose();
      } else if (event.key === 'Tab') {
        const elements = getTabbableElements(dialog);
        const first = elements[0];
        const last = elements.at(-1);
        if (!first || !last) {
          event.preventDefault();
          focusDialog();
        } else if (!dialog.contains(document.activeElement) || document.activeElement === dialog) {
          event.preventDefault();
          (event.shiftKey ? last : first).focus();
        } else if (event.shiftKey && document.activeElement === first) {
          event.preventDefault();
          last.focus();
        } else if (!event.shiftKey && document.activeElement === last) {
          event.preventDefault();
          first.focus();
        }
      }
    };
    const containFocus = (event: FocusEvent) => {
      if (isTop() && event.target instanceof Node && !dialog.contains(event.target)) focusDialog();
    };
    keyboardHandler.current = handleKeyDown;
    document.addEventListener('keydown', handleKeyDown);
    document.addEventListener('focusin', containFocus);
    if (!dialog.contains(document.activeElement)) focusDialog();
    return () => {
      const wasTop = isTop();
      unregister();
      keyboardHandler.current = () => {};
      document.removeEventListener('keydown', handleKeyDown);
      document.removeEventListener('focusin', containFocus);
      if (wasTop) {
        const survivingTop = topModal();
        if (survivingTop?.dialog) {
          if (
            previousActiveElement?.isConnected &&
            survivingTop.dialog.contains(previousActiveElement)
          ) previousActiveElement.focus({ preventScroll: true });
          else survivingTop.dialog.focus({ preventScroll: true });
        } else if (previousActiveElement?.isConnected) {
          previousActiveElement.focus({ preventScroll: true });
        }
      }
      if (topModal() === undefined) document.body.style.overflow = bodyOverflow;
    };
  }, [entry, focusOrigin, isOpen]);

  // Don't render if not open
  if (!isOpen || typeof document === 'undefined') return null;

  return (
    <ModalParentContext.Provider value={entry}>
      {createPortal(
        <div className={['atelier-modal-overlay', overlayClassName].filter(Boolean).join(' ')} data-placement={placement} onClick={handleOverlayClick}
          style={{ zIndex: layer }}
          onKeyDown={event => {
            // Portals bubble through the React tree: contain input before parent dialog traps run.
            keyboardHandler.current(event.nativeEvent);
            event.stopPropagation();
          }}>
          <div ref={attachModalRef} aria-modal="true" role="dialog" aria-labelledby={dialogLabelledBy} aria-label={dialogLabel}
            tabIndex={-1} className={['atelier-modal', className].filter(Boolean).join(' ')} style={{ maxWidth: sizes[size] || sizes.md }}>
            {(title || showCloseButton) && <div className="atelier-modal__header">
              {title && <h2 id={titleId}>{title}</h2>}
              {showCloseButton && <button type="button" className="atelier-dialog-icon-button" onClick={onClose} aria-label="Close modal"><X size={20} aria-hidden="true" /></button>}
            </div>}
            <div className="atelier-modal__content">{children}</div>
            {footer && <div className="atelier-modal__footer">{footer}</div>}
          </div>
        </div>, document.body
      )}
    </ModalParentContext.Provider>
  );
}

/**
 * Confirmation Modal - specialized modal for confirm/cancel actions
 */
export interface ConfirmModalProps {
  isOpen: boolean;
  onClose: () => void;
  onConfirm: () => void;
  title: string;
  message: ReactNode;
  confirmText?: string;
  cancelText?: string;
  variant?: 'default' | 'danger';
  loading?: boolean;
}

export function ConfirmModal({
  isOpen, onClose, onConfirm, title, message, confirmText = 'Confirm', cancelText = 'Cancel', variant = 'default', loading = false,
}: ConfirmModalProps) {
  return <Modal isOpen={isOpen} onClose={onClose} title={title} size="sm" closeOnEscape={!loading} closeOnOverlayClick={!loading} showCloseButton={!loading} footer={<>
    <button type="button" className="atelier-dialog-button" onClick={onClose} disabled={loading}>{cancelText}</button>
    <button type="button" className="atelier-dialog-button atelier-dialog-button--confirm" data-variant={variant} onClick={onConfirm} disabled={loading} aria-busy={loading}>
      {loading && <LoaderCircle size={16} className="atelier-dialog-spinner" aria-hidden="true" />}{confirmText}
    </button>
  </>}><div className="atelier-modal__message">{message}</div></Modal>;
}

export default Modal;
