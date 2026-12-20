import { CanActivate, ExecutionContext, Inject, Injectable, UnauthorizedException } from '@nestjs/common';
import { timingSafeEqual } from 'node:crypto';
import type { Request } from 'express';
import { APP_CONFIG } from '../../config/config';
import type { AppConfig } from '../../config/config';

/**
 * Requires `X-API-KEY: <key>` or `Authorization: Bearer <key>`.
 * Apply it with `@UseGuards(ApiKeyGuard)` on a controller or route.
 */
@Injectable()
export class ApiKeyGuard implements CanActivate {
  constructor(@Inject(APP_CONFIG) private readonly config: AppConfig) {}

  canActivate(context: ExecutionContext): boolean {
    const req = context.switchToHttp().getRequest<Request>();
    if (!apiKeyMatches(req.headers, this.config.apiKey)) {
      throw new UnauthorizedException('Missing or invalid API key');
    }
    return true;
  }
}

export function apiKeyMatches(headers: Request['headers'], expected: string): boolean {
  const fromHeader = headers['x-api-key'];
  const auth = headers.authorization;
  const presented =
    (Array.isArray(fromHeader) ? fromHeader[0] : fromHeader) ??
    (auth?.startsWith('Bearer ') ? auth.slice('Bearer '.length) : undefined);
  if (!presented) return false;
  return constantTimeEqual(presented.trim(), expected);
}

function constantTimeEqual(a: string, b: string): boolean {
  const x = Buffer.from(a);
  const y = Buffer.from(b);
  // timingSafeEqual needs equal lengths; compare against itself to keep timing flat.
  if (x.length !== y.length) {
    timingSafeEqual(y, y);
    return false;
  }
  return timingSafeEqual(x, y);
}
