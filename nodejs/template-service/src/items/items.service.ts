import { Injectable, Logger, NotFoundException } from '@nestjs/common';
import { randomUUID } from 'node:crypto';
import { Counter } from 'prom-client';
import { EventPublisher, topics } from '../events/events';
import { registry } from '../kit/metrics/metrics';
import { ItemsRepository } from './items.repository';
import type { Item } from './items.repository';

const itemsCreated = new Counter({
  name: 'template_service_items_created_total',
  help: 'Items created',
  registers: [registry],
});

@Injectable()
export class ItemsService {
  private readonly logger = new Logger(ItemsService.name);

  constructor(
    private readonly repo: ItemsRepository,
    private readonly events: EventPublisher,
  ) {}

  /** Creates an item and publishes `template-service.item.created`. */
  async create(name: string, description?: string): Promise<Item> {
    const item = await this.repo.insert({ id: randomUUID(), name, description: description ?? null });
    itemsCreated.inc();

    // The item is already committed; a failed publish is logged, not
    // returned. For guaranteed delivery use a transactional outbox table.
    const event = { id: item.id, name: item.name, created_at: item.createdAt.toISOString() };
    try {
      await this.events.publish(topics.ITEM_CREATED, item.id, event);
    } catch (e) {
      this.logger.error(`publishing item.created failed for ${item.id}: ${e instanceof Error ? e.message : String(e)}`);
    }
    return item;
  }

  list(limit: number, offset: number): Promise<{ rows: Item[]; total: number }> {
    return this.repo.list(limit, offset);
  }

  async get(id: string): Promise<Item> {
    const item = await this.repo.get(id);
    if (!item) throw new NotFoundException(`item ${id} not found`);
    return item;
  }
}
