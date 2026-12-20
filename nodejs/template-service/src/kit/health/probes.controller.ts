import { Controller, Get, HttpCode, Inject, Res } from '@nestjs/common';
import { ApiExcludeController } from '@nestjs/swagger';
import type { Response } from 'express';
import { ShutdownState } from '../shutdown';
import { READINESS_CHECKS, ReadinessCheck } from './readiness';

const CHECK_TIMEOUT_MS = 2_000;

/**
 * Liveness (`/health`, `/livez`): the process is up. Never checks dependencies,
 * so a database outage does not get every pod restarted.
 * Readiness (`/ready`, `/readyz`): every registered check passes and the
 * service is not shutting down.
 */
@ApiExcludeController()
@Controller()
export class ProbesController {
  constructor(
    @Inject(READINESS_CHECKS) private readonly checks: ReadinessCheck[],
    private readonly shutdown: ShutdownState,
  ) {}

  @Get(['health', 'livez'])
  @HttpCode(200)
  live(): { status: string } {
    return { status: 'ok' };
  }

  @Get(['ready', 'readyz'])
  async ready(@Res() res: Response): Promise<void> {
    if (this.shutdown.isShuttingDown) {
      res.status(503).json({ status: 'shutting_down', checks: {} });
      return;
    }
    const results = await Promise.all(
      this.checks.map(async (c) => {
        try {
          await withTimeout(c.check(), CHECK_TIMEOUT_MS);
          return [c.name, 'ok'] as const;
        } catch (e) {
          return [c.name, `error: ${e instanceof Error ? e.message : String(e)}`] as const;
        }
      }),
    );
    const healthy = results.every(([, r]) => r === 'ok');
    res
      .status(healthy ? 200 : 503)
      .json({ status: healthy ? 'ready' : 'not_ready', checks: Object.fromEntries(results) });
  }
}

function withTimeout<T>(p: Promise<T>, ms: number): Promise<T> {
  let timer: NodeJS.Timeout;
  return Promise.race([
    p,
    new Promise<T>((_, reject) => {
      timer = setTimeout(() => reject(new Error(`timed out after ${ms} ms`)), ms);
    }),
  ]).finally(() => clearTimeout(timer));
}
