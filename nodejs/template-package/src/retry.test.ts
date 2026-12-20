import { describe, expect, it, vi } from 'vitest';
import { backoffDelay, retry } from './retry.js';

const fast = { initialDelayMs: 1, maxDelayMs: 1 };

describe('retry', () => {
  it('returns the first success', async () => {
    let calls = 0;
    const result = await retry(
      (attempt) => {
        calls++;
        return attempt < 3 ? Promise.reject(new Error(`fail ${attempt}`)) : Promise.resolve('done');
      },
      { ...fast, maxAttempts: 5 },
    );
    expect(result).toBe('done');
    expect(calls).toBe(3);
  });

  it('rethrows the last error when attempts run out', async () => {
    let calls = 0;
    await expect(
      retry(() => Promise.reject(new Error(`fail ${++calls}`)), { ...fast, maxAttempts: 3 }),
    ).rejects.toThrow('fail 3');
  });

  it('stops at once when shouldRetry returns false', async () => {
    const op = vi.fn<() => Promise<never>>().mockRejectedValue(new Error('not found'));
    await expect(retry(op, { ...fast, shouldRetry: () => false })).rejects.toThrow('not found');
    expect(op).toHaveBeenCalledTimes(1);
  });

  it('reports each retry', async () => {
    const onRetry = vi.fn<(error: unknown, attempt: number, delayMs: number) => void>();
    await expect(retry(() => Promise.reject(new Error('x')), { ...fast, maxAttempts: 3, onRetry })).rejects.toThrow();
    expect(onRetry.mock.calls.map(([, attempt]) => attempt)).toEqual([1, 2]);
  });

  it('rejects with the abort reason while waiting', async () => {
    const controller = new AbortController();
    const op = vi.fn<() => Promise<never>>().mockRejectedValue(new Error('x'));
    const pending = retry(op, { initialDelayMs: 60_000, maxDelayMs: 60_000, signal: controller.signal });
    await vi.waitFor(() => {
      expect(op).toHaveBeenCalledTimes(1);
    });
    controller.abort(new Error('cancelled'));
    await expect(pending).rejects.toThrow('cancelled');
    expect(op).toHaveBeenCalledTimes(1);
  });

  it('rejects an invalid maxAttempts', async () => {
    await expect(retry(() => Promise.resolve(1), { maxAttempts: 0 })).rejects.toThrow(RangeError);
  });
});

describe('backoffDelay', () => {
  it('doubles within ±25% and caps', () => {
    for (let i = 0; i < 50; i++) {
      const d1 = backoffDelay(1, { initialDelayMs: 100, maxDelayMs: 1000 });
      const d3 = backoffDelay(3, { initialDelayMs: 100, maxDelayMs: 1000 });
      const d10 = backoffDelay(10, { initialDelayMs: 100, maxDelayMs: 1000 });
      expect(d1).toBeGreaterThanOrEqual(75);
      expect(d1).toBeLessThanOrEqual(125);
      expect(d3).toBeGreaterThanOrEqual(300);
      expect(d3).toBeLessThanOrEqual(500);
      expect(d10).toBeLessThanOrEqual(1250);
    }
  });
});
