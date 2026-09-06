import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { StrictMode, useState } from 'react';
import { Modal, ConfirmModal, type ModalProps } from './Modal';
import { renderToString } from 'react-dom/server';
import { SettingsScreen } from './SettingsScreen';
import { createMemoryPreferenceAdapter } from './settings';

afterEach(() => { cleanup(); document.body.style.overflow = ''; });

describe('Modal keyboard ownership', () => {
  it.each([
    { mode: 'normal', strict: false },
    { mode: 'StrictMode', strict: true },
  ])('orders and gives ownership to a simultaneously mounted nested modal ($mode)', ({ strict }) => {
    const opener = document.createElement('button');
    document.body.style.overflow = 'auto';
    document.body.append(opener);
    opener.focus();
    const outerClose = vi.fn();
    const innerClose = vi.fn();
    function NestedModalHarness() {
      const [outerOpen, setOuterOpen] = useState(true);
      const [innerOpen, setInnerOpen] = useState(true);
      const tree = <Modal isOpen={outerOpen} onClose={() => { outerClose(); setOuterOpen(false); }} title="Outer" showCloseButton={false}>
        Outer content
        <Modal isOpen={innerOpen} onClose={() => { innerClose(); setInnerOpen(false); }} title="Inner" showCloseButton={false}>
          <input aria-label="Inner field" />
        </Modal>
      </Modal>;
      return tree;
    }

    const view = render(strict ? <StrictMode><NestedModalHarness /></StrictMode> : <NestedModalHarness />);
    try {
      const outerDialog = screen.getByRole('dialog', { name: 'Outer' });
      const innerDialog = screen.getByRole('dialog', { name: 'Inner' });
      const innerInput = screen.getByLabelText('Inner field');
      const innerOverlay = innerDialog.parentElement;
      const outerOverlay = outerDialog.parentElement;
      expect(Number(innerOverlay?.style.zIndex)).toBeGreaterThan(Number(outerOverlay?.style.zIndex));

      innerInput.focus();
      expect(innerInput).toHaveFocus();
      fireEvent.keyDown(innerInput, { key: 'Escape' });
      expect(innerClose).toHaveBeenCalledTimes(1);
      expect(outerClose).not.toHaveBeenCalled();
      expect(screen.getByRole('dialog', { name: 'Outer' })).toBeInTheDocument();
      expect(document.body.style.overflow).toBe('hidden');
      expect(screen.getByRole('dialog', { name: 'Outer' }).contains(document.activeElement)).toBe(true);

      fireEvent.keyDown(screen.getByRole('dialog', { name: 'Outer' }), { key: 'Escape' });
      expect(outerClose).toHaveBeenCalledTimes(1);
      expect(opener).toHaveFocus();
      expect(document.body.style.overflow).toBe('auto');
    } finally {
      view.unmount();
      opener.remove();
      document.body.style.overflow = '';
    }
  });

  it('keeps last-open ownership for an unrelated shallow modal over a nested pair', () => {
    const outerClose = vi.fn();
    const innerClose = vi.fn();
    function NestedModalHarness() {
      const [innerOpen, setInnerOpen] = useState(true);
      return <Modal isOpen onClose={outerClose} title="Outer" showCloseButton={false}>
        <Modal isOpen={innerOpen} onClose={() => { innerClose(); setInnerOpen(false); }} title="Inner" showCloseButton={false}>
          <input aria-label="Nested field" />
        </Modal>
      </Modal>;
    }

    const nested = render(<NestedModalHarness />);
    const laterClose = vi.fn();
    const later = render(<Modal isOpen onClose={laterClose} title="Later" showCloseButton={false}>Later content</Modal>);
    try {
      fireEvent.keyDown(document, { key: 'Escape' });
      expect(laterClose).toHaveBeenCalledTimes(1);
      expect(innerClose).not.toHaveBeenCalled();
      expect(outerClose).not.toHaveBeenCalled();

      later.unmount();
      const nestedInput = screen.getByLabelText('Nested field');
      nestedInput.focus();
      fireEvent.keyDown(nestedInput, { key: 'Escape' });
      expect(innerClose).toHaveBeenCalledTimes(1);
      expect(outerClose).not.toHaveBeenCalled();
    } finally {
      later.unmount();
      nested.unmount();
    }
  });

  it('does not let editor shortcuts reach window handlers behind a dialog', () => {
    const shortcut = vi.fn();
    window.addEventListener('keydown', shortcut);
    try {
      render(<Modal isOpen onClose={() => {}}><input aria-label="Modal field" /></Modal>);
      fireEvent.keyDown(screen.getByLabelText('Modal field'), { key: 's', ctrlKey: true });
      expect(shortcut).not.toHaveBeenCalled();
    } finally { window.removeEventListener('keydown', shortcut); }
  });
  it('wraps Tab and Shift+Tab and excludes hidden and disabled controls', () => {
    render(<Modal isOpen onClose={() => {}} title="Example" showCloseButton={false}>
      <button>First</button><button disabled>Disabled</button><div hidden><button>Hidden</button></div><button>Last</button>
    </Modal>);
    const first = screen.getByText('First');
    const last = screen.getByText('Last');
    last.focus();
    fireEvent.keyDown(last, { key: 'Tab' });
    expect(document.activeElement).toBe(first);
    fireEvent.keyDown(first, { key: 'Tab', shiftKey: true });
    expect(document.activeElement).toBe(last);
  });

  it('keeps focus in an empty dialog and redirects outside focus', () => {
    render(<><button>Outside</button><Modal isOpen onClose={() => {}} title="Empty" showCloseButton={false}>Text</Modal></>);
    const dialog = screen.getByRole('dialog');
    dialog.focus();
    expect(fireEvent.keyDown(dialog, { key: 'Tab' })).toBe(false);
    screen.getByText('Outside').focus();
    expect(document.activeElement).toBe(dialog);
  });

  it('respects consumed Escape and composition, and consumes handled Escape', () => {
    const close = vi.fn();
    render(<Modal isOpen onClose={close}><input aria-label="Input" onKeyDown={event => { if (event.key === 'Escape') event.preventDefault(); }} /></Modal>);
    fireEvent.keyDown(screen.getByLabelText('Input'), { key: 'Escape' });
    fireEvent.keyDown(document, { key: 'Escape', isComposing: true });
    fireEvent.keyDown(document, { key: 'Escape', keyCode: 229 });
    expect(close).not.toHaveBeenCalled();
    expect(fireEvent.keyDown(document, { key: 'Escape' })).toBe(false);
    expect(close).toHaveBeenCalledTimes(1);
  });

  it('restores the opener without stealing focus when the callback changes', () => {
    const opener = document.createElement('button');
    document.body.append(opener);
    opener.focus();
    const view = render(<Modal isOpen onClose={() => {}}><input aria-label="Editing" /></Modal>);
    const input = screen.getByLabelText('Editing');
    input.focus();
    view.rerender(<Modal isOpen onClose={() => {}}><input aria-label="Editing" /></Modal>);
    expect(document.activeElement).toBe(input);
    view.unmount();
    expect(document.activeElement).toBe(opener);
    opener.remove();
  });

  it('restores the opener when a child requests autofocus', () => {
    const opener = document.createElement('button');
    document.body.append(opener);
    opener.focus();
    const view = render(<Modal isOpen onClose={() => {}}><input autoFocus /></Modal>);
    view.unmount();
    expect(document.activeElement).toBe(opener);
    opener.remove();
  });

  it('only closes the top modal and preserves scroll locking until all open dialogs close', () => {
    document.body.style.overflow = 'scroll';
    const lowerClose = vi.fn();
    const upperClose = vi.fn();
    const lower = render(<Modal isOpen onClose={lowerClose} title="Lower"><button>Lower action</button></Modal>);
    const upper = render(<Modal isOpen onClose={upperClose} title="Upper">Upper body</Modal>);
    render(<Modal isOpen={false} onClose={() => {}}>Closed</Modal>).unmount();
    expect(document.body.style.overflow).toBe('hidden');
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(upperClose).toHaveBeenCalledTimes(1);
    expect(lowerClose).not.toHaveBeenCalled();
    const dialogs = screen.getAllByRole('dialog');
    expect(dialogs[0]?.getAttribute('aria-labelledby')).not.toBe(dialogs[1]?.getAttribute('aria-labelledby'));
    upper.unmount();
    expect(document.body.style.overflow).toBe('hidden');
    lower.unmount();
    expect(document.body.style.overflow).toBe('scroll');
  });

  it('does not let Escape pass through a top modal that disables dismissal', () => {
    const close = vi.fn();
    render(<Modal isOpen onClose={close}>Lower</Modal>);
    render(<Modal isOpen closeOnEscape={false} onClose={close}>Upper</Modal>);
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(close).not.toHaveBeenCalled();
  });
});


describe('Modal presentation and pointer dismissal', () => {
  it.each([
    { size: 'sm', maxWidth: '384px' },
    { size: 'md', maxWidth: '448px' },
    { size: 'lg', maxWidth: '512px' },
    { size: 'xl', maxWidth: '576px' },
    { size: '2xl', maxWidth: '672px' },
    { size: '3xl', maxWidth: '768px' },
    { size: '4xl', maxWidth: '896px' },
    { size: 'full', maxWidth: '90vw' },
    { size: undefined, maxWidth: '448px' },
  ] satisfies { size: ModalProps['size']; maxWidth: string }[])(
    'uses the $size size max-width',
    ({ size, maxWidth }) => {
      render(<Modal isOpen onClose={() => {}} size={size}>Body</Modal>);
      expect(screen.getByRole('dialog').style.maxWidth).toBe(maxWidth);
    },
  );

  it('applies custom classes, drawer placement, and only dismisses the top overlay', () => {
    const close = vi.fn();
    render(<Modal isOpen onClose={close} title="Lower" className="custom-dialog" overlayClassName="custom-overlay" placement="right">Body</Modal>);
    const lower = screen.getByRole('dialog');
    expect(lower.classList.contains('custom-dialog')).toBe(true);
    expect(lower.parentElement?.classList.contains('custom-overlay')).toBe(true);
    expect(lower.parentElement?.getAttribute('data-placement')).toBe('right');
    fireEvent.click(lower);
    expect(close).not.toHaveBeenCalled();
    const upper = render(<Modal isOpen onClose={() => {}} title="Upper">Body</Modal>);
    fireEvent.click(lower.parentElement!);
    expect(close).not.toHaveBeenCalled();
    upper.unmount();
    fireEvent.click(lower.parentElement!);
    expect(close).toHaveBeenCalledTimes(1);
  });
  it('restores focus to a nested opener and locks scroll when the lower dialog closes first', () => {
    document.body.style.overflow = 'auto';
    const lower = render(<Modal isOpen onClose={() => {}}><button>Open child</button></Modal>);
    const opener = screen.getByText('Open child');
    opener.focus();
    const upper = render(<Modal isOpen onClose={() => {}}>Child</Modal>);
    upper.unmount();
    expect(document.activeElement).toBe(opener);
    const another = render(<Modal isOpen onClose={() => {}}>Another child</Modal>);
    lower.unmount();
    expect(document.body.style.overflow).toBe('hidden');
    another.unmount();
    expect(document.body.style.overflow).toBe('auto');
  });
});

describe('Modal accessible naming', () => {
  it('uses an existing title as the dialog name', () => {
    render(<Modal isOpen onClose={() => {}} title="Build options">Body</Modal>);

    expect(screen.getByRole('dialog', { name: 'Build options' })).toBeInTheDocument();
  });

  it('uses an explicit aria-label for a titleless dialog', () => {
    render(<Modal isOpen onClose={() => {}} aria-label="Build options">Body</Modal>);

    expect(screen.getByRole('dialog', { name: 'Build options' })).toBeInTheDocument();
  });

  it('uses the text referenced by an explicit aria-labelledby', () => {
    render(<><p id="dialog-label">Choose a build</p><Modal isOpen onClose={() => {}} aria-labelledby="dialog-label">Body</Modal></>);

    expect(screen.getByRole('dialog', { name: 'Choose a build' })).toBeInTheDocument();
  });

  it('prefers an explicit aria-label over an existing title', () => {
    render(<Modal isOpen onClose={() => {}} title="Generated title" aria-label="Preferred name">Body</Modal>);

    expect(screen.getByRole('dialog', { name: 'Preferred name' })).toBeInTheDocument();
  });

  it('falls back to Dialog when naming inputs are absent or blank', () => {
    const { rerender } = render(<Modal isOpen onClose={() => {}}>Body</Modal>);
    expect(screen.getByRole('dialog', { name: 'Dialog' })).toBeInTheDocument();

    rerender(<Modal isOpen onClose={() => {}} aria-label="   ">Body</Modal>);
    expect(screen.getByRole('dialog', { name: 'Dialog' })).toBeInTheDocument();

    rerender(<Modal isOpen onClose={() => {}} aria-labelledby="  ">Body</Modal>);
    expect(screen.getByRole('dialog', { name: 'Dialog' })).toBeInTheDocument();
  });
});


it('supports confirmation actions and disables them while loading', () => {
  const confirm = vi.fn();
  const close = vi.fn();
  const view = render(<ConfirmModal isOpen onClose={close} onConfirm={confirm} title="Delete" message="Remove this item?" variant="danger" />);
  fireEvent.click(screen.getByText('Confirm'));
  fireEvent.click(screen.getByText('Cancel'));
  expect(confirm).toHaveBeenCalledTimes(1);
  expect(close).toHaveBeenCalledTimes(1);
  view.rerender(<ConfirmModal isOpen onClose={close} onConfirm={confirm} title="Delete" message="Removing" loading />);
  fireEvent.click(screen.getByText('Confirm'));
  fireEvent.click(screen.getByText('Cancel'));
  expect(confirm).toHaveBeenCalledTimes(1);
  expect(close).toHaveBeenCalledTimes(1);
});


it('prevents every confirmation dismissal channel while loading', () => {
  const close = vi.fn();
  const view = render(<ConfirmModal isOpen onClose={close} onConfirm={() => {}} title="Busy" message="Working" loading />);
  expect(screen.queryByLabelText('Close modal')).toBeNull();
  fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Escape' });
  fireEvent.click(screen.getByRole('dialog').parentElement!);
  fireEvent.click(screen.getByText('Cancel'));
  expect(close).not.toHaveBeenCalled();
  view.rerender(<ConfirmModal isOpen onClose={close} onConfirm={() => {}} title="Busy" message="Finished" />);
  fireEvent.click(screen.getByLabelText('Close modal'));
  expect(close).toHaveBeenCalledTimes(1);
});

it('owns Escape and Tab before a containing settings extension handles portal events', () => {
  const closeSettings = vi.fn();
  const closeModal = vi.fn();
  render(<SettingsScreen open onOpenChange={closeSettings} registration={{ appId: 'dialog.test', version: 1, categories: [], preferenceAdapter: createMemoryPreferenceAdapter() }}
    extensionSections={[{ id: 'tools', label: 'Tools', content:
      <Modal isOpen onClose={closeModal} title="Nested" showCloseButton={false}><button>First nested</button><button>Last nested</button></Modal>
    }]} />);
  const first = screen.getByText('First nested');
  const last = screen.getByText('Last nested');
  last.focus();
  fireEvent.keyDown(last, { key: 'Tab' });
  expect(document.activeElement).toBe(first);
  fireEvent.keyDown(first, { key: 'Tab', shiftKey: true });
  expect(document.activeElement).toBe(last);
  fireEvent.keyDown(last, { key: 'Escape' });
  expect(closeModal).toHaveBeenCalledTimes(1);
  expect(closeSettings).not.toHaveBeenCalled();
});


it('renders safely without a document during server rendering', () => {
  vi.stubGlobal('document', undefined);
  try {
    expect(renderToString(<Modal isOpen onClose={() => {}}>Server content</Modal>)).toBe('');
  } finally {
    vi.unstubAllGlobals();
  }
});
