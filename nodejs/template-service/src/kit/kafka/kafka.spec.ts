import { Logger } from '@nestjs/common';
import type { Kafka, KafkaMessage } from 'kafkajs';
import { KafkaConsumerRunner, KafkaProducer, MessageHandler, PermanentError } from './kafka';

/**
 * Drives the consumer's retry and dead-letter logic with a fake kafkajs
 * client: `deliver` plays the part of the broker handing over one message.
 */
function setup(handler: MessageHandler) {
  let eachMessage!: (p: { topic: string; partition: number; message: KafkaMessage }) => Promise<void>;
  const consumer = {
    connect: jest.fn().mockResolvedValue(undefined),
    subscribe: jest.fn().mockResolvedValue(undefined),
    run: jest.fn((opts: { eachMessage: typeof eachMessage }) => {
      eachMessage = opts.eachMessage;
      return Promise.resolve();
    }),
    disconnect: jest.fn().mockResolvedValue(undefined),
  };
  const kafka = { consumer: () => consumer } as unknown as Kafka;
  const send = jest.fn<Promise<void>, [string, string | null, Buffer | null, Record<string, string>]>();
  send.mockResolvedValue(undefined);
  const dlq = { send } as unknown as KafkaProducer;
  const runner = new KafkaConsumerRunner(
    kafka,
    { brokers: ['x'], clientId: 'c', groupId: 'g', consumeTopics: ['t'], dlqSuffix: '.dlq', ssl: false },
    dlq,
    { maxAttempts: 3, initialBackoffMs: 1, maxBackoffMs: 1 },
  );
  const deliver = async (value: string) => {
    await runner.start(['t'], handler);
    await eachMessage({
      topic: 't',
      partition: 0,
      message: { key: Buffer.from('k'), value: Buffer.from(value), offset: '7', headers: {} } as KafkaMessage,
    });
  };
  return { deliver, send };
}

describe('KafkaConsumerRunner', () => {
  beforeAll(() => {
    Logger.overrideLogger(false);
  });
  afterAll(() => {
    Logger.overrideLogger(['log', 'error', 'warn', 'debug', 'verbose', 'fatal']);
  });

  it('hands JSON to the handler and does not dead-letter on success', async () => {
    const seen: unknown[] = [];
    const { deliver, send } = setup((m) => {
      seen.push(m.json());
      return Promise.resolve();
    });
    await deliver('{"a":1}');
    expect(seen).toEqual([{ a: 1 }]);
    expect(send).not.toHaveBeenCalled();
  });

  it('retries a failing handler, then dead-letters with the error', async () => {
    const handler = jest.fn().mockRejectedValue(new Error('db down'));
    const { deliver, send } = setup(handler);
    await deliver('{}');
    expect(handler).toHaveBeenCalledTimes(3);
    expect(send).toHaveBeenCalledWith(
      't.dlq',
      'k',
      Buffer.from('{}'),
      expect.objectContaining({ 'x-dlq-error': 'db down', 'x-dlq-source-offset': '7' }),
    );
  });

  it('dead-letters a permanent error without retrying', async () => {
    const handler = jest.fn().mockRejectedValue(new PermanentError('bad'));
    const { deliver, send } = setup(handler);
    await deliver('{}');
    expect(handler).toHaveBeenCalledTimes(1);
    expect(send).toHaveBeenCalledTimes(1);
  });

  it('treats invalid JSON as permanent', async () => {
    const handler = jest.fn((m: Parameters<MessageHandler>[0]) => {
      m.json();
      return Promise.resolve();
    });
    const { deliver, send } = setup(handler);
    await deliver('not json');
    expect(handler).toHaveBeenCalledTimes(1);
    expect(send.mock.calls[0][3]['x-dlq-error']).toMatch(/invalid JSON payload/);
  });
});
