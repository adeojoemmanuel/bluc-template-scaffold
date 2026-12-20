import { Inject, Injectable, Logger, OnApplicationBootstrap, OnApplicationShutdown } from '@nestjs/common';
import { Gauge } from 'prom-client';
import { APP_CONFIG } from '../config/config';
import type { AppConfig } from '../config/config';
import { ItemsRepository } from '../items/items.repository';
import { registry } from '../kit/metrics/metrics';

const itemsGauge = new Gauge({ name: 'template_service_items', help: 'Items stored', registers: [registry] });

/**
 * Example background worker: refreshes a gauge with the number of items
 * every TEMPLATE_SERVICE_WORKER_INTERVAL_SECS.
 *
 * Ticks never overlap, a failed tick is logged and retried next time, and
 * shutdown waits for the running tick to finish. Each tick must be safe to repeat.
 */
@Injectable()
export class ItemsGaugeWorker implements OnApplicationBootstrap, OnApplicationShutdown {
  private readonly logger = new Logger(ItemsGaugeWorker.name);
  private timer?: NodeJS.Timeout;
  private running?: Promise<void>;

  constructor(
    @Inject(APP_CONFIG) private readonly config: AppConfig,
    private readonly items: ItemsRepository,
  ) {}

  onApplicationBootstrap(): void {
    this.timer = setInterval(() => void this.tick(), this.config.workerIntervalMs);
    this.timer.unref();
    void this.tick();
  }

  async onApplicationShutdown(): Promise<void> {
    clearInterval(this.timer);
    await this.running;
  }

  tick(): Promise<void> {
    if (this.running) return this.running;
    this.running = this.items
      .count()
      .then((n) => itemsGauge.set(n))
      .catch((e) => this.logger.warn(`items-gauge tick failed: ${e instanceof Error ? e.message : String(e)}`))
      .finally(() => (this.running = undefined));
    return this.running;
  }
}
