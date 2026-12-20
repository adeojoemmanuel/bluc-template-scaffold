import { BeforeApplicationShutdown, Inject, Injectable, Logger } from '@nestjs/common';
import { APP_CONFIG } from '../config/config';
import type { AppConfig } from '../config/config';
import { sleep } from './retry';

/**
 * Graceful shutdown. On SIGTERM, readiness turns 503 first so the load
 * balancer stops sending traffic, then the service waits SHUTDOWN_DRAIN_SECS
 * before Nest closes the HTTP server, the consumer, workers and the database.
 */
@Injectable()
export class ShutdownState implements BeforeApplicationShutdown {
  private readonly logger = new Logger('shutdown');
  private stopping = false;

  constructor(@Inject(APP_CONFIG) private readonly config: AppConfig) {}

  get isShuttingDown(): boolean {
    return this.stopping;
  }

  async beforeApplicationShutdown(signal?: string): Promise<void> {
    this.stopping = true;
    this.logger.log(`received ${signal ?? 'shutdown'}; draining for ${this.config.shutdownDrainMs} ms`);
    if (this.config.shutdownDrainMs > 0) await sleep(this.config.shutdownDrainMs);
  }
}
