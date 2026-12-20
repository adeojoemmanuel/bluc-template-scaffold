/** Exponential backoff with jitter for any fallible async operation. */

export interface RetryPolicy {
  /** Total attempts including the first one. `1` means no retries. */
  maxAttempts: number;
  initialBackoffMs: number;
  maxBackoffMs: number;
}

export const DEFAULT_RETRY: RetryPolicy = { maxAttempts: 5, initialBackoffMs: 200, maxBackoffMs: 10_000 };

/** Delay before attempt `attempt + 1`: doubling, capped, with ±25% jitter. */
export function backoff(policy: RetryPolicy, attempt: number): number {
  const base = Math.min(policy.initialBackoffMs * 2 ** (attempt - 1), policy.maxBackoffMs);
  return Math.round(base * (0.75 + Math.random() * 0.5));
}

export const sleep = (ms: number): Promise<void> => new Promise((r) => setTimeout(r, ms));

/**
 * Runs `op` until it succeeds, `shouldRetry` returns false, or attempts run out.
 * The last error is rethrown.
 */
export async function retry<T>(
  op: (attempt: number) => Promise<T>,
  policy: RetryPolicy = DEFAULT_RETRY,
  shouldRetry: (error: unknown) => boolean = () => true,
): Promise<T> {
  for (let attempt = 1; ; attempt++) {
    try {
      return await op(attempt);
    } catch (e) {
      if (attempt >= policy.maxAttempts || !shouldRetry(e)) throw e;
      await sleep(backoff(policy, attempt));
    }
  }
}
