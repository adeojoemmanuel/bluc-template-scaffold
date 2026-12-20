import { INestApplication } from '@nestjs/common';
import { Test } from '@nestjs/testing';
import { AppModule } from '../../src/app.module';
import { AppConfig, loadConfig } from '../../src/config/config';
import { ItemsRepository } from '../../src/items/items.repository';
import { PrismaService } from '../../src/kit/db/prisma.service';
import { configureApp } from '../../src/setup';
import { InMemoryItems } from './in-memory-items';

export const API_KEY = 'test-key';

export function testConfig(overrides: NodeJS.ProcessEnv = {}): AppConfig {
  return loadConfig({
    DATABASE_URL: 'postgres://unused:unused@localhost:1/unused',
    SERVICE_API_KEY: API_KEY,
    LOG_LEVEL: 'error',
    TEMPLATE_SERVICE_WORKER_INTERVAL_SECS: '3600',
    ...overrides,
  });
}

/** The full app with storage in memory: no Postgres or Kafka needed. */
export async function createTestApp(): Promise<{ app: INestApplication; items: InMemoryItems }> {
  const items = new InMemoryItems();
  const moduleRef = await Test.createTestingModule({ imports: [AppModule.forRoot(testConfig())] })
    .overrideProvider(ItemsRepository)
    .useValue(items)
    .overrideProvider(PrismaService)
    .useValue({ name: 'postgres', check: () => Promise.resolve(), $disconnect: () => Promise.resolve() })
    .compile();
  const app = configureApp(moduleRef.createNestApplication({ logger: ['error'] }));
  await app.init();
  return { app, items };
}
