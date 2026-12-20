/** Options for {@link retry}. Every field is optional. */
export interface RetryOptions {
  /** Total attempts including the first one. `1` means no retries. Default 5. */
  maxAttempts?: number;
  /** Delay before the first retry, in milliseconds. Default 200. */
  initialDelayMs?: number;
  /** Upper bound for any single delay, in milliseconds. Default 10 000. */
  maxDelayMs?: number;
  /** Return false to stop retrying and rethrow at once (for example on a 4xx). Default: always retry. */
  shouldRetry?: (error: unknown, attempt: number) => boolean;
  /** Called before each wait, for logging. */
  onRetry?: (error: unknown, attempt: number, delayMs: number) => void;
  /** Aborts the wait between attempts; `retry` then rejects with the signal's reason. */
  signal?: AbortSignal;
}

const DEFAULTS = { maxAttempts: 5, initialDelayMs: 200, maxDelayMs: 10_000 } as const;

/**
 * Delay before retry number `attempt` (1-based): doubles each time, capped at
 * `maxDelayMs`, with ±25% jitter so many clients don't retry in lockstep.
 */
export function backoffDelay(
  attempt: number,
  options: Pick<RetryOptions, 'initialDelayMs' | 'maxDelayMs'> = {},
): number {
  const initial = options.initialDelayMs ?? DEFAULTS.initialDelayMs;
  const max = options.maxDelayMs ?? DEFAULTS.maxDelayMs;
  const base = Math.min(initial * 2 ** (attempt - 1), max);
  return Math.round(base * (0.75 + Math.random() * 0.5));
}

/**
 * Runs `operation` until it resolves, `shouldRetry` returns false, attempts
 * run out, or `signal` aborts. Rejects with the last error.
 *
 * @example
 * const user = await retry(() => fetchUser(id), {
 *   maxAttempts: 3,
 *   shouldRetry: (e) => !(e instanceof NotFoundError),
 * });
 */
export async function retry<T>(operation: (attempt: number) => Promise<T>, options: RetryOptions = {}): Promise<T> {
  const maxAttempts = options.maxAttempts ?? DEFAULTS.maxAttempts;
  if (!Number.isInteger(maxAttempts) || maxAttempts < 1) {
    throw new RangeError(`maxAttempts must be a positive integer, got ${maxAttempts}`);
  }

  for (let attempt = 1; ; attempt++) {
    options.signal?.throwIfAborted();
    try {
      return await operation(attempt);
    } catch (error) {
      if (attempt >= maxAttempts || options.shouldRetry?.(error, attempt) === false) throw error;
      const delay = backoffDelay(attempt, options);
      options.onRetry?.(error, attempt, delay);
      await wait(delay, options.signal);
    }
  }
}

function wait(ms: number, signal?: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    if (!signal) {
      setTimeout(resolve, ms);
      return;
    }
    if (signal.aborted) {
      reject(abortReason(signal));
      return;
    }
    const onAbort = () => {
      clearTimeout(timer);
      reject(abortReason(signal));
    };
    const timer = setTimeout(() => {
      signal.removeEventListener('abort', onAbort);
      resolve();
    }, ms);
    signal.addEventListener('abort', onAbort, { once: true });
  });
}

function abortReason(signal: AbortSignal): Error {
  const reason: unknown = signal.reason;
  return reason instanceof Error ? reason : new Error(String(reason));
}
