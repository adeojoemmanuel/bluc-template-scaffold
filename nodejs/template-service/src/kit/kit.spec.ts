import { apiKeyMatches } from './http/api-key.guard';
import { err, ok, paging } from './http/response';
import { backoff, retry } from './retry';

describe('paging', () => {
  it('clamps and offsets', () => {
    expect(paging()).toEqual({ page: 1, perPage: 20, offset: 0 });
    expect(paging({ page: 0, per_page: 500 })).toEqual({ page: 1, perPage: 100, offset: 0 });
    expect(paging({ page: 3, per_page: 10 })).toEqual({ page: 3, perPage: 10, offset: 20 });
  });
});

describe('envelope', () => {
  it('omits empty fields', () => {
    expect(JSON.parse(JSON.stringify(ok(1)))).toEqual({ success: true, data: 1 });
    expect(JSON.parse(JSON.stringify(err('nope')))).toEqual({ success: false, error: 'nope' });
  });
});

describe('apiKeyMatches', () => {
  it('accepts the header and a bearer token', () => {
    expect(apiKeyMatches({ 'x-api-key': 's3cret' }, 's3cret')).toBe(true);
    expect(apiKeyMatches({ authorization: 'Bearer s3cret' }, 's3cret')).toBe(true);
  });

  it('rejects wrong, missing and prefix keys', () => {
    expect(apiKeyMatches({ 'x-api-key': 'wrong' }, 's3cret')).toBe(false);
    expect(apiKeyMatches({ 'x-api-key': 's3' }, 's3cret')).toBe(false);
    expect(apiKeyMatches({ authorization: 'Basic s3cret' }, 's3cret')).toBe(false);
    expect(apiKeyMatches({}, 's3cret')).toBe(false);
  });
});

describe('retry', () => {
  const fast = { maxAttempts: 3, initialBackoffMs: 1, maxBackoffMs: 1 };

  it('retries until success', async () => {
    let calls = 0;
    await expect(
      retry(() => (++calls < 3 ? Promise.reject(new Error('x')) : Promise.resolve('done')), fast),
    ).resolves.toBe('done');
    expect(calls).toBe(3);
  });

  it('stops at maxAttempts and rethrows the last error', async () => {
    let calls = 0;
    await expect(retry(() => Promise.reject(new Error(`fail ${++calls}`)), fast)).rejects.toThrow('fail 3');
  });

  it('does not retry when shouldRetry says no', async () => {
    let calls = 0;
    await expect(
      retry(
        () => {
          calls++;
          return Promise.reject(new Error('x'));
        },
        fast,
        () => false,
      ),
    ).rejects.toThrow();
    expect(calls).toBe(1);
  });

  it('caps the backoff', () => {
    const policy = { maxAttempts: 10, initialBackoffMs: 100, maxBackoffMs: 1000 };
    expect(backoff(policy, 1)).toBeLessThanOrEqual(125);
    expect(backoff(policy, 9)).toBeLessThanOrEqual(1250);
  });
});
