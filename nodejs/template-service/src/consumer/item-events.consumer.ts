import { Inject, Injectable, Logger, OnApplicationBootstrap, OnApplicationShutdown } from '@nestjs/common';
import type { Kafka } from 'kafkajs';
import { APP_CONFIG } from '../config/config';
import type { AppConfig } from '../config/config';
import { ItemsRepository } from '../items/items.repository';
import { KafkaConsumerRunner, KafkaProducer, PermanentError, ReceivedMessage } from '../kit/kafka/kafka';
import { KAFKA } from '../kit/kit.module';

interface ItemEvent {
  id: string;
  name: string;
}

/**
 * Example Kafka consumer. Runs only when KAFKA_BROKERS and
 * TEMPLATE_SERVICE_CONSUME_TOPICS are both set.
 *
 * Throw PermanentError for failures that never pass on retry (bad payload).
 * Any other error is retried, then dead-lettered to `<topic>.dlq`.
 * Delivery is at-least-once, so handling must be idempotent.
 */
@Injectable()
export class ItemEventsConsumer implements OnApplicationBootstrap, OnApplicationShutdown {
  private readonly logger = new Logger(ItemEventsConsumer.name);
  private runner?: KafkaConsumerRunner;

  constructor(
    @Inject(APP_CONFIG) private readonly config: AppConfig,
    @Inject(KAFKA) private readonly kafka: Kafka | null,
    @Inject(KafkaProducer) private readonly producer: KafkaProducer | null,
    private readonly items: ItemsRepository,
  ) {}

  onApplicationBootstrap(): void {
    const topics = this.config.kafka?.consumeTopics ?? [];
    if (!this.kafka || !this.producer || !this.config.kafka || topics.length === 0) return;
    this.runner = new KafkaConsumerRunner(this.kafka, this.config.kafka, this.producer);
    // Not awaited: the HTTP server starts while the consumer joins its group.
    this.runner
      .start(topics, (m) => this.handle(m))
      .catch((e) => this.logger.error(`consumer failed to start: ${e instanceof Error ? e.message : String(e)}`));
  }

  async onApplicationShutdown(): Promise<void> {
    await this.runner?.stop();
  }

  async handle(message: ReceivedMessage): Promise<void> {
    const event = message.json<ItemEvent>();
    if (typeof event?.id !== 'string' || typeof event.name !== 'string') {
      throw new PermanentError('item event needs string id and name');
    }
    // Idempotent read: replaying the message changes nothing. A database
    // error here is retryable, so it is not caught.
    const exists = (await this.items.get(event.id)) !== null;
    this.logger.log(
      `received item event topic=${message.topic} item_id=${event.id} name=${event.name} exists=${exists}`,
    );
  }
}
