import { Inject, Injectable, OnModuleDestroy } from '@nestjs/common';
import { PrismaPg } from '@prisma/adapter-pg';
import { APP_CONFIG } from '../../config/config';
import type { AppConfig } from '../../config/config';
import { PrismaClient } from '../../generated/prisma/client';
import { ReadinessCheck } from '../health/readiness';

/**
 * The Prisma client, connected through node-postgres. Every query runs in
 * this service's own schema (DATABASE_SCHEMA). Migrations are not run here:
 * `prisma migrate deploy` runs before the process starts (see docker-entrypoint.sh).
 */
@Injectable()
export class PrismaService extends PrismaClient implements OnModuleDestroy, ReadinessCheck {
  readonly name = 'postgres';

  constructor(@Inject(APP_CONFIG) config: AppConfig) {
    const adapter = new PrismaPg(
      { connectionString: config.database.url, max: config.database.maxConnections },
      { schema: config.database.schema },
    );
    // Query errors are not logged here: the exception filter maps expected ones
    // (unique violation, not found) to 4xx and logs the rest as 500s.
    super({ adapter, log: ['warn'] });
  }

  async check(): Promise<void> {
    await this.$queryRaw`SELECT 1`;
  }

  async onModuleDestroy(): Promise<void> {
    await this.$disconnect();
  }
}
