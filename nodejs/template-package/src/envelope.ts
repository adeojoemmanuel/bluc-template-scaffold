/**
 * The response envelope every Bluchain service returns:
 * `{ "success": true, "data": T }` or `{ "success": false, "error": string }`.
 */
export type ApiResponse<T> = ApiSuccess<T> | ApiFailure;

export interface ApiSuccess<T> {
  success: true;
  data: T;
}

export interface ApiFailure {
  success: false;
  error: string;
}

/** A page of results, as list endpoints return it inside `data`. */
export interface Paginated<T> {
  items: T[];
  total: number;
  page: number;
  per_page: number;
}

export function ok<T>(data: T): ApiSuccess<T> {
  return { success: true, data };
}

export function fail(error: string): ApiFailure {
  return { success: false, error };
}

/** Thrown by {@link unwrap} when a response reports failure. */
export class ApiResponseError extends Error {
  constructor(
    message: string,
    /** HTTP status, when the caller passed one. */
    readonly status?: number,
  ) {
    super(message);
    this.name = 'ApiResponseError';
  }
}

/** True if `value` has the shape of an {@link ApiResponse}. Use it on parsed JSON from another service. */
export function isApiResponse(value: unknown): value is ApiResponse<unknown> {
  if (typeof value !== 'object' || value === null) return false;
  const v = value as Record<string, unknown>;
  if (v.success === true) return 'data' in v;
  if (v.success === false) return typeof v.error === 'string';
  return false;
}

/**
 * Returns `data` from a successful response, or throws {@link ApiResponseError}.
 *
 * @example
 * const res = await fetch(url, { headers: { 'X-API-KEY': key } });
 * const item = unwrap<Item>(await res.json(), res.status);
 */
// T is supplied by the caller to type the result, so it appears only once by design.
// eslint-disable-next-line @typescript-eslint/no-unnecessary-type-parameters
export function unwrap<T>(response: unknown, status?: number): T {
  if (!isApiResponse(response)) {
    throw new ApiResponseError('response is not an ApiResponse envelope', status);
  }
  if (!response.success) throw new ApiResponseError(response.error, status);
  return response.data as T;
}
