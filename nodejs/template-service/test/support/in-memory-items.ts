import { Prisma } from '../../src/generated/prisma/client';
import { Item, ItemsRepository } from '../../src/items/items.repository';

/** ItemsRepository kept in memory, with the same unique-name rule as Postgres. */
export class InMemoryItems extends ItemsRepository {
  readonly rows: Item[] = [];

  insert(item: { id: string; name: string; description: string | null }): Promise<Item> {
    if (this.rows.some((r) => r.name === item.name)) {
      return Promise.reject(
        new Prisma.PrismaClientKnownRequestError('Unique constraint failed on the fields: (`name`)', {
          code: 'P2002',
          clientVersion: 'test',
        }),
      );
    }
    // Strictly increasing timestamps keep "newest first" deterministic.
    const last = this.rows.at(-1)?.createdAt.getTime() ?? 0;
    const row: Item = { ...item, createdAt: new Date(Math.max(Date.now(), last + 1)) };
    this.rows.push(row);
    return Promise.resolve(row);
  }

  list(limit: number, offset: number): Promise<{ rows: Item[]; total: number }> {
    const sorted = [...this.rows].sort((a, b) => b.createdAt.getTime() - a.createdAt.getTime());
    return Promise.resolve({ rows: sorted.slice(offset, offset + limit), total: this.rows.length });
  }

  get(id: string): Promise<Item | null> {
    return Promise.resolve(this.rows.find((r) => r.id === id) ?? null);
  }

  count(): Promise<number> {
    return Promise.resolve(this.rows.length);
  }
}
