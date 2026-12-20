import { ApiProperty, ApiPropertyOptional } from '@nestjs/swagger';
import { Type } from 'class-transformer';
import { IsInt, IsOptional, Min } from 'class-validator';

/**
 * The response envelope shared by every service:
 * `{ "success": bool, "data"?: T, "error"?: string }`.
 * Empty fields are omitted, as in the Rust kit.
 */
export interface ApiResponse<T> {
  success: boolean;
  data?: T;
  error?: string;
}

export function ok<T>(data: T): ApiResponse<T> {
  return { success: true, data };
}

export function err(message: string): ApiResponse<never> {
  return { success: false, error: message };
}

/** Standard paginated list. */
export interface PaginatedResponse<T> {
  items: T[];
  total: number;
  page: number;
  per_page: number;
}

export function paginated<T>(items: T[], total: number, page: number, perPage: number): PaginatedResponse<T> {
  return { items, total, page, per_page: perPage };
}

/** `?page=&per_page=` query parameters. Normalise them with {@link paging}. */
export class PaginationQuery {
  @ApiPropertyOptional({ description: 'Page number, from 1', example: 1 })
  @IsOptional()
  @Type(() => Number)
  @IsInt()
  @Min(0)
  page?: number;

  @ApiPropertyOptional({ description: 'Items per page, 1-100 (default 20)', example: 20 })
  @IsOptional()
  @Type(() => Number)
  @IsInt()
  @Min(0)
  per_page?: number;
}

/** Normalises page/per_page: page >= 1, per_page in 1..=100 (default 20). */
export function paging(q: PaginationQuery = {}): { page: number; perPage: number; offset: number } {
  const page = Math.max(q.page ?? 1, 1);
  const perPage = Math.min(Math.max(q.per_page ?? 20, 1), 100);
  return { page, perPage, offset: (page - 1) * perPage };
}

/** OpenAPI shape of an error response. */
export class ApiErrorResponse {
  @ApiProperty({ example: false })
  success!: boolean;

  @ApiProperty({ example: 'item 0193… not found' })
  error!: string;
}
