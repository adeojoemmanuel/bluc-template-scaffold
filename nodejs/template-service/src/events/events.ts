import { Logger } from '@nestjs/common';
import { KafkaProducer } from '../kit/kafka/kafka';

/**
 * Outbound events.
 *
 * Services depend on the {@link EventPublisher} abstract class, not on Kafka,
 * so they can be tested without a broker and the service runs locally
 * without one.
 */

/** Topics this service publishes. Prefix them with the service name so ownership is obvious on a shared cluster. */
export const topics = {
  ITEM_CREATED: 'template-service.item.created',
} as const;

export abstract class EventPublisher {
  abstract publish(topic: string, key: string, payload: unknown): Promise<void>;
}

/** Publishes JSON to Kafka, with retries. */
export class KafkaPublisher extends EventPublisher {
  constructor(private readonly producer: KafkaProducer) {
    super();
  }

  publish(topic: string, key: string, payload: unknown): Promise<void> {
    return this.producer.sendJson(topic, key, payload);
  }
}

/** Logs each event instead of publishing it. Used when KAFKA_BROKERS is unset. */
export class LogPublisher extends EventPublisher {
  private readonly logger = new Logger('events');

  publish(topic: string, key: string, payload: unknown): Promise<void> {
    this.logger.log(`event (log-only publisher) topic=${topic} key=${key} payload=${JSON.stringify(payload)}`);
    return Promise.resolve();
  }
}
