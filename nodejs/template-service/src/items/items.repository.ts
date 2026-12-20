import { Injectable } from '@nestjs/common';
import { PrismaService } from '../kit/db/prisma.service';

export interface Item {
  id: string;
  name: string;
  description: string | null;
  createdAt: Date;
}

/**
 * Storage for items. The service depends on this abstract class, so HTTP
 * tests can swap in an in-memory version (see test/support/in-memory-items.ts).
 */
export abstract class ItemsRepository {
  /** Throws Prisma P2002 (mapped to 409) when the name is taken. */
  abstract insert(item: { id: string; name: string; description: string | null }): Promise<Item>;
  /** One page, newest first, plus the total count. */
  abstract list(limit: number, offset: number): Promise<{ rows: Item[]; total: number }>;
  abstract get(id: string): Promise<Item | null>;
  abstract count(): Promise<number>;
}

@Injectable()
export class PrismaItemsRepository extends ItemsRepository {
  constructor(private readonly prisma: PrismaService) {
    super();
  }

  insert(item: { id: string; name: string; description: string | null }): Promise<Item> {
    return this.prisma.item.create({ data: item });
  }

  async list(limit: number, offset: number): Promise<{ rows: Item[]; total: number }> {
    const [rows, total] = await this.prisma.$transaction([
      this.prisma.item.findMany({ orderBy: [{ createdAt: 'desc' }, { id: 'asc' }], take: limit, skip: offset }),
      this.prisma.item.count(),
    ]);
    return { rows, total };
  }

  get(id: string): Promise<Item | null> {
    return this.prisma.item.findUnique({ where: { id } });
  }

  count(): Promise<number> {
    return this.prisma.item.count();
  }
}
