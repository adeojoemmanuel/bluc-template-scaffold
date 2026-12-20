import { describe, expect, it } from 'vitest';
import { ApiResponseError, fail, isApiResponse, ok, unwrap } from './envelope.js';

describe('envelope', () => {
  it('builds both shapes', () => {
    expect(ok({ id: 1 })).toEqual({ success: true, data: { id: 1 } });
    expect(fail('nope')).toEqual({ success: false, error: 'nope' });
  });

  it.each([
    [{ success: true, data: null }, true],
    [{ success: false, error: 'x' }, true],
    [{ success: true }, false],
    [{ success: false }, false],
    [{ data: 1 }, false],
    [null, false],
    ['ok', false],
  ])('isApiResponse(%j) is %s', (value, expected) => {
    expect(isApiResponse(value)).toBe(expected);
  });

  it('unwraps data', () => {
    expect(unwrap<number>({ success: true, data: 42 })).toBe(42);
  });

  it('throws the service error with the status', () => {
    try {
      unwrap({ success: false, error: 'item not found' }, 404);
      expect.unreachable();
    } catch (e) {
      expect(e).toBeInstanceOf(ApiResponseError);
      expect(e).toMatchObject({ message: 'item not found', status: 404 });
    }
  });

  it('throws on a body that is not an envelope', () => {
    expect(() => unwrap('<html>', 502)).toThrow('not an ApiResponse envelope');
  });
});
