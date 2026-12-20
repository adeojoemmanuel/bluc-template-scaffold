import { loadConfig } from './config';

const required = { DATABASE_URL: 'postgres://u:p@localhost/db', SERVICE_API_KEY: 'k' };

describe('loadConfig', () => {
  it('applies defaults', () => {
    const c = loadConfig(required);
    expect(c.http.port).toBe(8080);
    expect(c.database.schema).toBe('template_service');
    expect(c.kafka).toBeUndefined();
    expect(c.metricsEnabled).toBe(true);
    expect(c.workerIntervalMs).toBe(30_000);
  });

  it('prefers TEMPLATE_SERVICE_PORT over HTTP_PORT over PORT', () => {
    expect(loadConfig({ ...required, PORT: '1', HTTP_PORT: '2' }).http.port).toBe(2);
    expect(loadConfig({ ...required, PORT: '1', HTTP_PORT: '2', TEMPLATE_SERVICE_PORT: '3' }).http.port).toBe(3);
  });

  it('lists every missing required variable', () => {
    expect(() => loadConfig({})).toThrow(/DATABASE_URL[\s\S]*SERVICE_API_KEY/);
  });

  it('treats empty variables as unset', () => {
    expect(loadConfig({ ...required, KAFKA_BROKERS: '' }).kafka).toBeUndefined();
  });

  it('parses Kafka settings', () => {
    const c = loadConfig({
      ...required,
      KAFKA_BROKERS: 'a:9092, b:9092',
      TEMPLATE_SERVICE_CONSUME_TOPICS: 't1,t2',
      KAFKA_SECURITY_PROTOCOL: 'sasl_ssl',
      KAFKA_SASL_USERNAME: 'user',
      KAFKA_SASL_PASSWORD: 'pass',
    });
    expect(c.kafka).toMatchObject({
      brokers: ['a:9092', 'b:9092'],
      consumeTopics: ['t1', 't2'],
      ssl: true,
      sasl: { mechanism: 'scram-sha-512', username: 'user', password: 'pass' },
    });
  });

  it('requires SASL credentials with a SASL protocol', () => {
    expect(() => loadConfig({ ...required, KAFKA_BROKERS: 'a:9092', KAFKA_SECURITY_PROTOCOL: 'sasl_ssl' })).toThrow(
      /KAFKA_SASL_USERNAME/,
    );
  });

  it('rejects an unsafe schema name', () => {
    expect(() => loadConfig({ ...required, DATABASE_SCHEMA: 'x"; drop' })).toThrow(/DATABASE_SCHEMA/);
  });
});
