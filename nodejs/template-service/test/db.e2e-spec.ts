import { execFileSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { Prisma } from '../src/generated/prisma/client';
import { PrismaItemsRepository } from '../src/items/items.repository';
import { PrismaService } from '../src/kit/db/prisma.service';
import { testConfig } from './support/app';

/**
 * Postgres round-trips through the real repository. Runs only when
 * TEST_DATABASE_URL is set (`make test-db` sets it). Each run migrates a
 * fresh schema and drops it afterwards.
 */
const url = process.env.TEST_DATABASE_URL;
const describeDb = url ? describe : describe.skip;

describeDb('Postgres', () => {
  const schema = `test_${randomUUID().replaceAll('-', '').slice(0, 12)}`;
  let prisma: PrismaService;
  let repo: PrismaItemsRepository;

  beforeAll(() => {
    execFileSync('npx', ['prisma', 'migrate', 'deploy'], {
      env: { ...process.env, DATABASE_URL: url, DATABASE_SCHEMA: schema },
      stdio: 'pipe',
    });
    prisma = new PrismaService(testConfig({ DATABASE_URL: url, DATABASE_SCHEMA: schema }));
    repo = new PrismaItemsRepository(prisma);
  }, 60_000);

  afterAll(async () => {
    if (!prisma) return;
    await prisma.$executeRawUnsafe(`DROP SCHEMA IF EXISTS "${schema}" CASCADE`);
    await prisma.$disconnect();
  });

  it('passes its readiness check', async () => {
    await expect(prisma.check()).resolves.toBeUndefined();
  });

  it('inserts, reads, lists and counts', async () => {
    const a = await repo.insert({ id: randomUUID(), name: 'a', description: null });
    const b = await repo.insert({ id: randomUUID(), name: 'b', description: 'bee' });

    expect(await repo.get(a.id)).toEqual(a);
    expect(await repo.get(randomUUID())).toBeNull();
    expect(await repo.count()).toBe(2);

    const page = await repo.list(1, 0);
    expect(page.total).toBe(2);
    expect(page.rows.map((r) => r.id)).toEqual([b.id]);
  });

  it('rejects a duplicate name with P2002', async () => {
    await repo.insert({ id: randomUUID(), name: 'unique', description: null });
    await expect(repo.insert({ id: randomUUID(), name: 'unique', description: null })).rejects.toMatchObject({
      constructor: Prisma.PrismaClientKnownRequestError,
      code: 'P2002',
    });
  });
});
