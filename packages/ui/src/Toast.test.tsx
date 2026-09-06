import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ToastProvider, toast, useToast } from './Toast';

beforeEach(() => vi.useFakeTimers());
afterEach(() => { cleanup(); vi.useRealTimers(); });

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
  render(<ToastProvider>{null}</ToastProvider>);
  act(() => toast.info('Action waiting', { duration: 1000, action: { label: 'Proceed', onClick: () => {} } }));
  expect(screen.queryByText('Action waiting')).toBeNull();
  act(() => vi.advanceTimersByTime(5000));
  await act(async () => { dialog.remove(); });
  expect(screen.getByText('Action waiting')).toBeTruthy();
  expect(screen.getByText('Proceed')).toBeTruthy();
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
