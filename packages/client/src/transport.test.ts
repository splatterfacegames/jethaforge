import { describe, expect, it, vi } from 'vitest';
import { BinaryTransportError, createHttpBinaryTransport } from './transport';

describe('HTTP binary transport', () => {
  it('preserves request/response bytes and requests binary content', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(async () => new Response(new Uint8Array([0, 255, 17]), { headers: { 'Content-Type': 'application/octet-stream' } }));
    const client = createHttpBinaryTransport({ baseUrl: '/api', fetch });
    expect(await client.post('/operations', new Uint8Array([0, 128, 255]))).toEqual(new Uint8Array([0, 255, 17]));
    expect(fetch.mock.calls[0]?.[0]).toBe('/api/operations');
    const request = fetch.mock.calls[0]?.[1];
    expect(new Headers(request?.headers).get('Accept')).toBe('application/octet-stream');
    expect(new Uint8Array(request?.body as ArrayBuffer)).toEqual(new Uint8Array([0, 128, 255]));
  });
  it('retains a structured domain rejection and status', async () => {
    const client = createHttpBinaryTransport({ baseUrl: '/api', fetch: async () => Response.json({ code: 'REVISION_CONFLICT', detail: 'Reload the current revision.' }, { status: 409 }) });
    await expect(client.get('/garments/example')).rejects.toMatchObject({ status: 409, problem: { code: 'REVISION_CONFLICT' } });
  });
  it('bounds streamed responses even without a Content-Length header', async () => {
    const client = createHttpBinaryTransport({ baseUrl: '/api', maxResponseBytes: 4, fetch: async () => new Response(new Uint8Array(5), { headers: { 'Content-Type': 'application/octet-stream' } }) });
    await expect(client.get('/large')).rejects.toThrow('limit');
  });
  it('retains bounded binary error bytes for the callers registered Problem codec', async () => {
    const errorBytes = new Uint8Array([0, 128, 255, 42]);
    const client = createHttpBinaryTransport({ baseUrl: '/api', fetch: async () => new Response(errorBytes, { status: 409, headers: { 'Content-Type': 'application/octet-stream' } }) });
    await expect(client.get('/conflict')).rejects.toMatchObject({ status: 409, responseBytes: errorBytes, contentType: 'application/octet-stream' });
  });
  it('rejects a non-binary success and external paths', async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(async () => Response.json({ unexpected: true }));
    const client = createHttpBinaryTransport({ baseUrl: '/api', fetch });
    await expect(client.get('/wrong')).rejects.toBeInstanceOf(BinaryTransportError);
    await expect(client.get('https://elsewhere.example/data')).rejects.toThrow('relative');
    expect(fetch).toHaveBeenCalledTimes(1);
  });
});
