import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ToastProvider, toast, useToast } from './Toast';

beforeEach(() => vi.useFakeTimers());
afterEach(() => { cleanup(); vi.useRealTimers(); });

function ToastCount() {
  const { toasts } = useToast();
  return <output data-testid="toast-count">{toasts.length}</output>;
}

describe('Toast notifications', () => {
  it('announces ordinary messages politely and errors assertively, then auto dismisses', () => {
    render(<ToastProvider><span>App</span></ToastProvider>);
    act(() => { toast.success('Saved'); toast.error('Failed', { duration: 0 }); });
    expect(screen.getByRole('status').textContent).toContain('Saved');
    expect(screen.getByRole('alert').textContent).toContain('Failed');
    act(() => vi.advanceTimersByTime(5000));
    act(() => vi.advanceTimersByTime(200));
    expect(screen.queryByText('Saved')).toBeNull();
    expect(screen.getByText('Failed')).toBeTruthy();
  });
  it('invokes actions once and supports manual dismissal', () => {
    const action = vi.fn();
    render(<ToastProvider>{null}</ToastProvider>);
    act(() => toast.info('Undo available', { duration: 0, action: { label: 'Undo', onClick: action } }));
    const undo = screen.getByText('Undo');
    fireEvent.click(undo);
    fireEvent.click(undo);
    expect(action).toHaveBeenCalledTimes(1);
    act(() => vi.advanceTimersByTime(200));
    expect(screen.queryByText('Undo available')).toBeNull();
    act(() => toast.info('Dismiss me', { duration: 0 }));
    fireEvent.click(screen.getByLabelText('Dismiss'));
    act(() => vi.advanceTimersByTime(200));
    expect(screen.queryByText('Dismiss me')).toBeNull();
  });
  it('dismisses a toast when its action throws without consuming the error', () => {
    const error = new Error('Action failed');
    const action = vi.fn(() => { throw error; });
    render(<ToastProvider>{null}</ToastProvider>);
    act(() => toast.info('Retry available', { duration: 0, action: { label: 'Retry', onClick: action } }));
    const retry = screen.getByRole('button', { name: 'Retry' });
    const onError = vi.fn((event: ErrorEvent) => event.preventDefault());
    window.addEventListener('error', onError);
    try {
      fireEvent.click(retry);
    } finally {
      window.removeEventListener('error', onError);
    }
    expect(onError).toHaveBeenCalledTimes(1);
    expect(onError.mock.calls[0]?.[0].error).toBe(error);
    expect(action).toHaveBeenCalledTimes(1);
    expect(screen.queryByText('Retry available')).toBeNull();
    expect(screen.queryByRole('button', { name: 'Retry' })).toBeNull();
    fireEvent.click(retry);
    expect(action).toHaveBeenCalledTimes(1);
  });
  it('clears timers when notifications are cleared or the provider unmounts', () => {
    function Controls() { const { clearToasts } = useToast(); return <button onClick={clearToasts}>Clear</button>; }
    const view = render(<ToastProvider><Controls /></ToastProvider>);
    act(() => toast.show('Pending'));
    expect(vi.getTimerCount()).toBe(1);
    fireEvent.click(screen.getByText('Clear'));
    expect(vi.getTimerCount()).toBe(0);
    act(() => toast.show('Another'));
    view.unmount();
    expect(vi.getTimerCount()).toBe(0);
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    expect(toast.show('Unavailable')).toBe('');
    warn.mockRestore();
  });
  it('keeps nondismissible notifications until explicitly removed', () => {
    function Controls() { const { toasts, removeToast } = useToast(); return <button onClick={() => removeToast(toasts[0]!.id)}>Remove</button>; }
    render(<ToastProvider><Controls /></ToastProvider>);
    act(() => toast.warning('Persistent', { duration: 0, dismissible: false }));
    expect(screen.queryByLabelText('Dismiss')).toBeNull();
    fireEvent.click(screen.getByText('Remove'));
    expect(screen.queryByText('Persistent')).toBeNull();
  });
  it('replaces a visible toast carrying the same dedupeKey and restarts its duration', () => {
    render(<ToastProvider><ToastCount /></ToastProvider>);
    let firstId = '';
    let secondId = '';
    act(() => { firstId = toast.error('Sync failed', { duration: 1000, dedupeKey: 'sync' }); });
    act(() => vi.advanceTimersByTime(900));
    act(() => { secondId = toast.error('Sync failed again', { duration: 1000, dedupeKey: 'sync' }); });
    expect(secondId).toBe(firstId);
    expect(screen.getByTestId('toast-count')).toHaveTextContent('1');
    expect(screen.queryByText('Sync failed')).toBeNull();
    expect(screen.getByText('Sync failed again')).toBeTruthy();
    act(() => vi.advanceTimersByTime(900));
    expect(screen.getByText('Sync failed again')).toBeTruthy();
    act(() => vi.advanceTimersByTime(100));
    act(() => vi.advanceTimersByTime(200));
    expect(screen.queryByText('Sync failed again')).toBeNull();
    act(() => toast.error('Sync failed once more', { duration: 0, dedupeKey: 'sync' }));
    expect(screen.getByTestId('toast-count')).toHaveTextContent('1');
  });
  it('appends when the dedupeKey is absent, empty, or distinct', () => {
    render(<ToastProvider><ToastCount /></ToastProvider>);
    act(() => toast.info('Same words', { duration: 0 }));
    act(() => toast.info('Same words', { duration: 0 }));
    act(() => toast.info('Keyed', { duration: 0, dedupeKey: '' }));
    act(() => toast.info('Keyed', { duration: 0, dedupeKey: '' }));
    act(() => toast.info('First key', { duration: 0, dedupeKey: 'a' }));
    act(() => toast.info('Second key', { duration: 0, dedupeKey: 'b' }));
    expect(screen.getByTestId('toast-count')).toHaveTextContent('6');
    act(() => toast.info('First key replaced', { duration: 0, dedupeKey: 'a' }));
    expect(screen.getByTestId('toast-count')).toHaveTextContent('6');
    expect(screen.getByText('First key replaced')).toBeTruthy();
  });
  it('keeps a replaced toast in its position and takes the new content', () => {
    render(<ToastProvider><ToastCount /></ToastProvider>);
    act(() => toast.info('Sync started', { duration: 0, dedupeKey: 'k' }));
    act(() => toast.success('Build done', { duration: 0 }));
    act(() => toast.error('Sync halted', { duration: 0, dedupeKey: 'k', title: 'Still failing' }));
    const items = document.querySelectorAll('.atelier-toast-container > .atelier-toast');
    expect(items).toHaveLength(2);
    expect(items[0]).toHaveAttribute('role', 'alert');
    expect(items[0]!.textContent).toContain('Still failing');
    expect(items[0]!.textContent).toContain('Sync halted');
    expect(items[1]!.textContent).toContain('Build done');
    expect(screen.getByTestId('toast-count')).toHaveTextContent('2');
  });
  it('cancels an in-progress exit when a keyed toast repeats', () => {
    render(<ToastProvider><ToastCount /></ToastProvider>);
    act(() => toast.error('Sync failed', { duration: 0, dedupeKey: 'sync' }));
    fireEvent.click(screen.getByLabelText('Dismiss'));
    expect(screen.getByText('Sync failed').closest('[role="alert"]')).toHaveAttribute('data-exiting', 'true');
    act(() => toast.error('Sync failed again', { duration: 0, dedupeKey: 'sync' }));
    expect(screen.getByText('Sync failed again').closest('[role="alert"]')).toHaveAttribute('data-exiting', 'false');
    expect(screen.getByLabelText('Dismiss')).toBeEnabled();
    act(() => vi.advanceTimersByTime(300));
    expect(screen.getByTestId('toast-count')).toHaveTextContent('1');
  });
  it('keeps keyboard focus and the hover pause across a replace', () => {
    render(<ToastProvider><ToastCount /></ToastProvider>);
    const retry = { label: 'Retry', onClick: () => {} };
    act(() => toast.info('Retry available', { duration: 1000, dedupeKey: 'retry', action: retry }));
    const actionButton = screen.getByRole('button', { name: 'Retry' });
    act(() => { actionButton.focus(); fireEvent.focus(actionButton); });
    act(() => toast.error('Retry failed again', { duration: 1000, dedupeKey: 'retry', action: retry }));
    expect(document.activeElement).toBe(actionButton);
    fireEvent.mouseEnter(screen.getByRole('alert'));
    act(() => vi.advanceTimersByTime(5000));
    expect(screen.getByText('Retry failed again')).toBeTruthy();
    fireEvent.blur(actionButton);
    fireEvent.mouseLeave(screen.getByRole('alert'));
    act(() => vi.advanceTimersByTime(1000));
    act(() => vi.advanceTimersByTime(200));
    expect(screen.getByTestId('toast-count')).toHaveTextContent('0');
    expect(screen.queryByText('Retry failed again')).toBeNull();
  });
});


it('restores the previous imperative provider when the latest provider unmounts', () => {
  const first = render(<ToastProvider>{null}</ToastProvider>);
  const second = render(<ToastProvider>{null}</ToastProvider>);
  act(() => toast.info('Newest'));
  second.unmount();
  expect(screen.queryByText('Newest')).toBeNull();
  act(() => toast.info('Previous'));
  expect(screen.getByText('Previous')).toBeTruthy();
  first.unmount();
  expect(vi.getTimerCount()).toBe(0);
});


it('pauses the remaining dismissal duration while hovered or keyboard focused', () => {
  render(<ToastProvider>{null}</ToastProvider>);
  act(() => toast.info('Read this', { duration: 1000, action: { label: 'Act', onClick: () => {} } }));
  act(() => vi.advanceTimersByTime(500));
  fireEvent.mouseEnter(screen.getByRole('status'));
  act(() => vi.advanceTimersByTime(2000));
  fireEvent.focus(screen.getByText('Act'));
  fireEvent.mouseLeave(screen.getByRole('status'));
  act(() => vi.advanceTimersByTime(2000));
  expect(screen.getByText('Read this')).toBeTruthy();
  fireEvent.blur(screen.getByText('Act'));
  act(() => vi.advanceTimersByTime(500));
  act(() => vi.advanceTimersByTime(200));
  expect(screen.queryByText('Read this')).toBeNull();
});

it('defers action notifications until a modal releases keyboard focus', async () => {
  const dialog = document.createElement('div');
  dialog.setAttribute('aria-modal', 'true');
  document.body.append(dialog);
  try {
    render(<ToastProvider>{null}</ToastProvider>);
    act(() => toast.info('Action waiting', { duration: 1000, action: { label: 'Proceed', onClick: () => {} } }));
    expect(screen.queryByText('Action waiting')).toBeNull();
    act(() => vi.advanceTimersByTime(5000));
    await act(async () => { dialog.remove(); });
    expect(screen.getByText('Action waiting')).toBeTruthy();
    expect(screen.getByText('Proceed')).toBeTruthy();
    act(() => vi.advanceTimersByTime(999));
    expect(screen.getByText('Action waiting')).toBeTruthy();
    act(() => vi.advanceTimersByTime(1));
    expect(screen.getByRole('status')).toHaveAttribute('data-exiting', 'true');
    act(() => vi.advanceTimersByTime(200));
    expect(screen.queryByText('Action waiting')).toBeNull();
  } finally { dialog.remove(); }
});

it('removes a manually exiting action toast while a modal defers it', async () => {
  const dialog = document.createElement('div');
  dialog.setAttribute('aria-modal', 'true');
  const view = render(<ToastProvider><ToastCount /></ToastProvider>);
  try {
    act(() => toast.info('Retry available', { duration: 0, action: { label: 'Retry', onClick: () => {} } }));
    fireEvent.click(screen.getByLabelText('Dismiss'));
    expect(screen.getByText('Retry available').closest('[role="status"]')).toHaveAttribute('data-exiting', 'true');

    await act(async () => { document.body.append(dialog); });
    expect(screen.queryByText('Retry available')).toBeNull();
    expect(screen.queryByText('Retry')).toBeNull();
    expect(screen.getByTestId('toast-count')).toHaveTextContent('1');

    act(() => vi.advanceTimersByTime(250));
    expect(screen.getByTestId('toast-count')).toHaveTextContent('0');

    await act(async () => { dialog.remove(); });
    expect(screen.queryByText('Retry available')).toBeNull();
    expect(screen.queryByText('Retry')).toBeNull();
  } finally {
    dialog.remove();
    view.unmount();
  }
});

it('removes an automatically exiting toast while the modal stays open', async () => {
  const dialog = document.createElement('div');
  dialog.setAttribute('aria-modal', 'true');
  const view = render(<ToastProvider><ToastCount /></ToastProvider>);
  try {
    act(() => toast.info('Automatic retry', { duration: 100, action: { label: 'Retry', onClick: () => {} } }));
    act(() => vi.advanceTimersByTime(100));
    expect(screen.getByText('Automatic retry').closest('[role="status"]')).toHaveAttribute('data-exiting', 'true');

    await act(async () => { document.body.append(dialog); });
    expect(screen.queryByText('Automatic retry')).toBeNull();
    expect(screen.queryByText('Retry')).toBeNull();
    expect(screen.getByTestId('toast-count')).toHaveTextContent('1');

    act(() => vi.advanceTimersByTime(250));
    expect(screen.getByTestId('toast-count')).toHaveTextContent('0');
  } finally {
    dialog.remove();
    view.unmount();
  }
});

it('finishes automatic exit when the modal closes before 200 ms', async () => {
  const dialog = document.createElement('div');
  dialog.setAttribute('aria-modal', 'true');
  const view = render(<ToastProvider><ToastCount /></ToastProvider>);
  try {
    act(() => toast.info('Closeable retry', { duration: 100, action: { label: 'Retry', onClick: () => {} } }));
    act(() => vi.advanceTimersByTime(100));
    expect(screen.getByText('Closeable retry').closest('[role="status"]')).toHaveAttribute('data-exiting', 'true');

    await act(async () => { document.body.append(dialog); });
    expect(screen.queryByText('Closeable retry')).toBeNull();
    act(() => vi.advanceTimersByTime(100));

    await act(async () => { dialog.remove(); });
    expect(screen.getByText('Closeable retry').closest('[role="status"]')).toHaveAttribute('data-exiting', 'true');
    expect(screen.getByRole('button', { name: 'Retry' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Dismiss' })).toBeDisabled();

    act(() => vi.advanceTimersByTime(100));
    expect(screen.getByTestId('toast-count')).toHaveTextContent('0');
    expect(screen.queryByText('Closeable retry')).toBeNull();
  } finally {
    dialog.remove();
    view.unmount();
  }
});


it('permanently removes an action notification when its action opens a modal', async () => {
  const dialog = document.createElement('div');
  dialog.setAttribute('aria-modal', 'true');
  render(<ToastProvider>{null}</ToastProvider>);
  act(() => toast.info('Open preferences', { duration: 0, action: { label: 'Open', onClick: () => document.body.append(dialog) } }));
  await act(async () => { fireEvent.click(screen.getByText('Open')); });
  expect(screen.queryByText('Open preferences')).toBeNull();
  await act(async () => { dialog.remove(); });
  expect(screen.queryByText('Open preferences')).toBeNull();
});

it.each(['hidden', 'inert', 'display', 'visibility'])('ignores a modal inside a %s ancestor and responds when revealed', async kind => {
  const ancestor = document.createElement('div');
  const dialog = document.createElement('div');
  dialog.setAttribute('aria-modal', 'true');
  ancestor.append(dialog);
  if (kind === 'hidden' || kind === 'inert') ancestor.setAttribute(kind, '');
  else if (kind === 'display') ancestor.style.display = 'none';
  else ancestor.style.visibility = 'hidden';
  document.body.append(ancestor);
  try {
    render(<ToastProvider>{null}</ToastProvider>);
    act(() => toast.info('Available', { duration: 0, action: { label: 'Act', onClick: () => {} } }));
    expect(screen.getByText('Available')).toBeTruthy();
    await act(async () => { ancestor.removeAttribute('hidden'); ancestor.removeAttribute('inert'); ancestor.removeAttribute('style'); });
    expect(screen.queryByText('Available')).toBeNull();
    await act(async () => { ancestor.remove(); });
    expect(screen.getByText('Available')).toBeTruthy();
  } finally { ancestor.remove(); }
});
