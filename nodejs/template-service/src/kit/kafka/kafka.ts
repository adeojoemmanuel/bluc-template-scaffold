import { Logger, OnApplicationBootstrap, OnApplicationShutdown } from '@nestjs/common';
import { Consumer, IHeaders, Kafka, KafkaMessage, logLevel, Producer, SASLOptions } from 'kafkajs';
import { AppConfig } from '../../config/config';
import { ReadinessCheck } from '../health/readiness';
import { Counter, Histogram } from 'prom-client';
import { registry } from '../metrics/metrics';
import { backoff, DEFAULT_RETRY, retry, RetryPolicy, sleep } from '../retry';

type KafkaConfig = NonNullable<AppConfig['kafka']>;

export function createKafka(cfg: KafkaConfig): Kafka {
  return new Kafka({
    clientId: cfg.clientId,
    brokers: cfg.brokers,
    ssl: cfg.ssl,
    // The union in AppConfig maps one-to-one onto kafkajs' SASLOptions.
    sasl: cfg.sasl as SASLOptions | undefined,
    logLevel: logLevel.WARN,
  });
}

/**
 * JSON producer with retries. Connects in the background, so the service
 * starts even when the broker is down; readiness reports it until it connects.
 */
export class KafkaProducer implements ReadinessCheck, OnApplicationBootstrap, OnApplicationShutdown {
  readonly name = 'kafka';
  private readonly logger = new Logger('kafka');
  private readonly producer: Producer;
  private connected = false;
  private connecting?: Promise<void>;

  constructor(kafka: Kafka) {
    this.producer = kafka.producer({ allowAutoTopicCreation: true, idempotent: true, maxInFlightRequests: 5 });
    this.producer.on(this.producer.events.CONNECT, () => (this.connected = true));
    this.producer.on(this.producer.events.DISCONNECT, () => (this.connected = false));
  }

  onApplicationBootstrap(): void {
    this.connect().catch((e) => this.logger.error(`producer connect failed: ${errorText(e)}`));
  }

  async onApplicationShutdown(): Promise<void> {
    await this.disconnect();
  }

  connect(): Promise<void> {
    this.connecting ??= retry(() => this.producer.connect(), { ...DEFAULT_RETRY, maxAttempts: Infinity }).catch((e) => {
      this.connecting = undefined;
      throw e;
    });
    return this.connecting;
  }

  check(): Promise<void> {
    return this.connected ? Promise.resolve() : Promise.reject(new Error('producer not connected'));
  }

  async sendJson(topic: string, key: string, payload: unknown, headers?: IHeaders): Promise<void> {
    await this.send(topic, key, Buffer.from(JSON.stringify(payload)), headers);
  }

  async send(topic: string, key: string | null, value: Buffer | null, headers?: IHeaders): Promise<void> {
    await this.connect();
    await retry(() => this.producer.send({ topic, messages: [{ key, value, headers }] }), DEFAULT_RETRY);
  }

  async disconnect(): Promise<void> {
    try {
      await this.producer.disconnect();
    } catch (e) {
      this.logger.warn(`producer disconnect failed: ${String(e)}`);
    }
  }
}

/** A failure that will never pass on retry (bad payload): goes straight to the DLQ. */
export class PermanentError extends Error {
  constructor(message: string, options?: { cause?: unknown }) {
    super(message, options);
    this.name = 'PermanentError';
  }
}

export interface ReceivedMessage {
  topic: string;
  partition: number;
  offset: string;
  key: string | null;
  headers: IHeaders;
  value: Buffer | null;
  /** Parses the value as JSON; a bad payload throws {@link PermanentError}. */
  json<T>(): T;
}

/**
 * Handles one message. Throw {@link PermanentError} for failures that never
 * pass on retry; any other error is retried with backoff, then dead-lettered.
 * Delivery is at-least-once, so handling must be idempotent.
 */
export type MessageHandler = (message: ReceivedMessage) => Promise<void>;

const consumed = new Counter({
  name: 'kafka_messages_consumed_total',
  help: 'Kafka messages handled, by topic and outcome (ok, dlq)',
  labelNames: ['topic', 'outcome'],
  registers: [registry],
});
const consumeDuration = new Histogram({
  name: 'kafka_message_handle_duration_seconds',
  help: 'Time to handle one Kafka message, retries included',
  labelNames: ['topic', 'outcome'],
  registers: [registry],
});

/**
 * Runs a consumer group over `topics`. Offsets are committed only after a
 * message is handled or safely in `<topic><dlqSuffix>`.
 */
export class KafkaConsumerRunner {
  private readonly logger = new Logger('kafka-consumer');
  private readonly consumer: Consumer;
  private stopping = false;

  constructor(
    kafka: Kafka,
    private readonly cfg: KafkaConfig,
    private readonly dlq: KafkaProducer,
    private readonly policy: RetryPolicy = DEFAULT_RETRY,
  ) {
    this.consumer = kafka.consumer({ groupId: cfg.groupId });
  }

  async start(topics: string[], handler: MessageHandler): Promise<void> {
    await retry(() => this.consumer.connect(), { ...DEFAULT_RETRY, maxAttempts: Infinity });
    await this.consumer.subscribe({ topics, fromBeginning: false });
    await this.consumer.run({
      eachMessage: async ({ topic, partition, message }) => {
        await this.handle(toReceived(topic, partition, message), handler);
      },
    });
    this.logger.log(`consuming ${topics.join(', ')} as group ${this.cfg.groupId}`);
  }

  async stop(): Promise<void> {
    this.stopping = true;
    await this.consumer.disconnect();
  }

  private async handle(message: ReceivedMessage, handler: MessageHandler): Promise<void> {
    const started = process.hrtime.bigint();
    let lastError: unknown;
    for (let attempt = 1; attempt <= this.policy.maxAttempts; attempt++) {
      try {
        await handler(message);
        record(message.topic, 'ok', started);
        return;
      } catch (e) {
        lastError = e;
        if (e instanceof PermanentError || attempt === this.policy.maxAttempts || this.stopping) break;
        const delay = backoff(this.policy, attempt);
        this.logger.warn(
          `handler failed (topic=${message.topic} offset=${message.offset} attempt=${attempt}), retrying in ${delay} ms: ${errorText(e)}`,
        );
        await sleep(delay);
      }
    }
    if (this.stopping && !(lastError instanceof PermanentError)) {
      // Not committed: another consumer picks it up after the rebalance.
      throw lastError;
    }
    await this.deadLetter(message, lastError);
    record(message.topic, 'dlq', started);
  }

  /** Publishes to the DLQ, retrying until it works or shutdown starts. */
  private async deadLetter(message: ReceivedMessage, error: unknown): Promise<void> {
    const dlqTopic = `${message.topic}${this.cfg.dlqSuffix}`;
    const headers: IHeaders = {
      ...message.headers,
      'x-dlq-error': errorText(error).slice(0, 1000),
      'x-dlq-source-topic': message.topic,
      'x-dlq-source-partition': String(message.partition),
      'x-dlq-source-offset': message.offset,
    };
    this.logger.error(`sending message to ${dlqTopic} (offset=${message.offset}): ${errorText(error)}`);
    for (let attempt = 1; ; attempt++) {
      try {
        await this.dlq.send(dlqTopic, message.key, message.value, headers);
        return;
      } catch (e) {
        if (this.stopping) throw e;
        this.logger.error(`dead-letter publish failed, retrying: ${errorText(e)}`);
        await sleep(backoff(this.policy, attempt));
      }
    }
  }
}

function toReceived(topic: string, partition: number, m: KafkaMessage): ReceivedMessage {
  return {
    topic,
    partition,
    offset: m.offset,
    key: m.key?.toString() ?? null,
    headers: m.headers ?? {},
    value: m.value,
    json<T>(): T {
      try {
        return JSON.parse(m.value?.toString() ?? '') as T;
      } catch (e) {
        throw new PermanentError(`invalid JSON payload: ${errorText(e)}`, { cause: e });
      }
    },
  };
}

function record(topic: string, outcome: 'ok' | 'dlq', started: bigint): void {
  consumed.inc({ topic, outcome });
  consumeDuration.observe({ topic, outcome }, Number(process.hrtime.bigint() - started) / 1e9);
}

function errorText(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}
