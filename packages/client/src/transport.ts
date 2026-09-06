export class BinaryTransportError extends Error {
  constructor(message: string, readonly status: number, readonly problem?: unknown, readonly responseBytes?: Uint8Array, readonly contentType?: string) {
    super(message);
    this.name = 'BinaryTransportError';
  }
}

export interface HttpBinaryTransportOptions {
  baseUrl: string;
  fetch?: typeof globalThis.fetch;
  maxResponseBytes?: number;
}
export interface BinaryTransport {
  get(path: string, signal?: AbortSignal): Promise<Uint8Array>;
  post(path: string, bytes: Uint8Array, signal?: AbortSignal): Promise<Uint8Array>;
}

export function createHttpBinaryTransport(options: HttpBinaryTransportOptions): BinaryTransport {
  const fetcher = options.fetch ?? globalThis.fetch;
  const limit = options.maxResponseBytes ?? 16 * 1024 * 1024;
  if (!Number.isSafeInteger(limit) || limit < 1) throw new Error('Response limit must be a positive integer');
  const base = options.baseUrl.replace(/\/+$/, '');

  async function request(path: string, method: 'GET' | 'POST', bytes?: Uint8Array, signal?: AbortSignal) {
    if (!path.startsWith('/') || path.startsWith('//') || /[\\\r\n]/.test(path)) {
      throw new Error('Transport path must be relative to its configured service');
    }
    const response = await fetcher(`${base}${path}`, {
      method,
      headers: { Accept: 'application/octet-stream', ...(bytes ? { 'Content-Type': 'application/octet-stream' } : {}) },
      body: bytes ? Uint8Array.from(bytes).buffer : undefined,
      signal,
      credentials: 'same-origin',
      redirect: 'error',
    });
    const advertised = response.headers.get('Content-Length');
    if (advertised && /^\d+$/.test(advertised) && Number(advertised) > limit) {
      await response.body?.cancel();
      throw new BinaryTransportError('Response exceeds byte limit', response.status);
    }
    const reader = response.body?.getReader();
    const chunks: Uint8Array[] = [];
    let length = 0;
    if (reader) {
      try {
        while (true) {
          const item = await reader.read();
          if (item.done) break;
          length += item.value.byteLength;
          if (length > limit) {
            await reader.cancel();
            throw new BinaryTransportError('Response exceeds byte limit', response.status);
          }
          chunks.push(item.value);
        }
      } finally { reader.releaseLock(); }
    }
    const result = new Uint8Array(length);
    let offset = 0;
    for (const chunk of chunks) { result.set(chunk, offset); offset += chunk.byteLength; }
    if (!response.ok) {
      let problem: unknown;
      try { problem = JSON.parse(new TextDecoder().decode(result)); } catch { /* Binary/domain errors need the caller's codec. */ }
      const detail = problem && typeof problem === 'object' && 'detail' in problem && typeof problem.detail === 'string' ? problem.detail : `Request failed (${response.status})`;
      throw new BinaryTransportError(detail, response.status, problem, result, response.headers.get('Content-Type') ?? undefined);
    }
    if (response.headers.get('Content-Type')?.split(';')[0]?.trim() !== 'application/octet-stream') {
      throw new BinaryTransportError('Expected a binary response', response.status, undefined, result, response.headers.get('Content-Type') ?? undefined);
    }
    return result;
  }
  return {
    get: (path, signal) => request(path, 'GET', undefined, signal),
    post: (path, bytes, signal) => request(path, 'POST', bytes, signal),
  };
}
