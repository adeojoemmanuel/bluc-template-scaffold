import { z } from 'zod';

/**
 * Every setting the service reads, validated once at startup. Values come
 * from the environment or `.env` (the real environment wins). Variable
 * names match the Rust template so both run under the same deployment config.
 * Service-specific variables use the `TEMPLATE_SERVICE_` prefix.
 */

const bool = z.enum(['true', 'false', '1', '0']).transform((v) => v === 'true' || v === '1');

const csv = z.string().transform((v) =>
  v
    .split(',')
    .map((s) => s.trim())
    .filter(Boolean),
);

const optionalString = z
  .string()
  .optional()
  .transform((v) => (v && v.trim() ? v.trim() : undefined));

const EnvSchema = z.object({
  // --- Required ---------------------------------------------------------
  DATABASE_URL: z.string().min(1, 'DATABASE_URL is required'),
  SERVICE_API_KEY: z.string().min(1, 'SERVICE_API_KEY is required'),

  // --- Database ---------------------------------------------------------
  DATABASE_SCHEMA: z
    .string()
    .regex(/^[a-z_][a-z0-9_]*$/, 'DATABASE_SCHEMA must be a lowercase identifier')
    .default('template_service'),
  DATABASE_MAX_CONNECTIONS: z.coerce.number().int().positive().default(10),

  // --- HTTP -------------------------------------------------------------
  TEMPLATE_SERVICE_PORT: z.coerce.number().int().positive().optional(),
  HTTP_PORT: z.coerce.number().int().positive().optional(),
  PORT: z.coerce.number().int().positive().optional(),
  HTTP_REQUEST_TIMEOUT_SECS: z.coerce.number().int().positive().default(30),

  // --- Kafka (optional) -------------------------------------------------
  KAFKA_BROKERS: csv.optional(),
  KAFKA_CLIENT_ID: z.string().default('template-service'),
  KAFKA_GROUP_ID: z.string().default('template-service'),
  TEMPLATE_SERVICE_CONSUME_TOPICS: csv.optional(),
  KAFKA_DLQ_SUFFIX: z.string().default('.dlq'),
  KAFKA_SECURITY_PROTOCOL: z.enum(['plaintext', 'ssl', 'sasl_plaintext', 'sasl_ssl']).default('plaintext'),
  KAFKA_SASL_MECHANISM: z.enum(['PLAIN', 'SCRAM-SHA-256', 'SCRAM-SHA-512']).default('SCRAM-SHA-512'),
  KAFKA_SASL_USERNAME: optionalString,
  KAFKA_SASL_PASSWORD: optionalString,

  // --- Telemetry and shutdown -------------------------------------------
  LOG_LEVEL: z.enum(['fatal', 'error', 'warn', 'log', 'debug', 'verbose']).default('log'),
  LOG_FORMAT: z.enum(['text', 'json']).default('text'),
  METRICS_ENABLED: bool.default(true),
  SHUTDOWN_DRAIN_SECS: z.coerce.number().int().nonnegative().default(0),

  // --- Service-specific -------------------------------------------------
  TEMPLATE_SERVICE_WORKER_INTERVAL_SECS: z.coerce.number().int().positive().default(30),
});

export type Env = z.infer<typeof EnvSchema>;

export interface AppConfig {
  http: { port: number; requestTimeoutMs: number };
  apiKey: string;
  database: { url: string; schema: string; maxConnections: number };
  kafka?: {
    brokers: string[];
    clientId: string;
    groupId: string;
    consumeTopics: string[];
    dlqSuffix: string;
    ssl: boolean;
    sasl?: { mechanism: 'plain' | 'scram-sha-256' | 'scram-sha-512'; username: string; password: string };
  };
  log: { level: Env['LOG_LEVEL']; json: boolean };
  metricsEnabled: boolean;
  shutdownDrainMs: number;
  workerIntervalMs: number;
}

/** Injection token for {@link AppConfig}. */
export const APP_CONFIG = Symbol('APP_CONFIG');

/** Parses and validates the environment. Throws with every problem listed. */
export function loadConfig(env: NodeJS.ProcessEnv = process.env): AppConfig {
  // Treat empty variables as unset, as `.env` files often leave them blank.
  const cleaned = Object.fromEntries(Object.entries(env).filter(([, v]) => v !== undefined && v !== ''));
  const parsed = EnvSchema.safeParse(cleaned);
  if (!parsed.success) {
    const problems = parsed.error.issues.map((i) => `  ${i.path.join('.')}: ${i.message}`).join('\n');
    throw new Error(`Invalid configuration:\n${problems}`);
  }
  const e = parsed.data;

  const protocol = e.KAFKA_SECURITY_PROTOCOL;
  const usesSasl = protocol.startsWith('sasl');
  if (usesSasl && (!e.KAFKA_SASL_USERNAME || !e.KAFKA_SASL_PASSWORD)) {
    throw new Error(
      `Invalid configuration:\n  KAFKA_SASL_USERNAME and KAFKA_SASL_PASSWORD are required when KAFKA_SECURITY_PROTOCOL=${protocol}`,
    );
  }

  return {
    http: {
      port: e.TEMPLATE_SERVICE_PORT ?? e.HTTP_PORT ?? e.PORT ?? 8080,
      requestTimeoutMs: e.HTTP_REQUEST_TIMEOUT_SECS * 1000,
    },
    apiKey: e.SERVICE_API_KEY,
    database: { url: e.DATABASE_URL, schema: e.DATABASE_SCHEMA, maxConnections: e.DATABASE_MAX_CONNECTIONS },
    kafka: e.KAFKA_BROKERS?.length
      ? {
          brokers: e.KAFKA_BROKERS,
          clientId: e.KAFKA_CLIENT_ID,
          groupId: e.KAFKA_GROUP_ID,
          consumeTopics: e.TEMPLATE_SERVICE_CONSUME_TOPICS ?? [],
          dlqSuffix: e.KAFKA_DLQ_SUFFIX,
          ssl: protocol === 'ssl' || protocol === 'sasl_ssl',
          sasl: usesSasl
            ? {
                mechanism: e.KAFKA_SASL_MECHANISM.toLowerCase() as 'plain' | 'scram-sha-256' | 'scram-sha-512',
                username: e.KAFKA_SASL_USERNAME!,
                password: e.KAFKA_SASL_PASSWORD!,
              }
            : undefined,
        }
      : undefined,
    log: { level: e.LOG_LEVEL, json: e.LOG_FORMAT === 'json' },
    metricsEnabled: e.METRICS_ENABLED,
    shutdownDrainMs: e.SHUTDOWN_DRAIN_SECS * 1000,
    workerIntervalMs: e.TEMPLATE_SERVICE_WORKER_INTERVAL_SECS * 1000,
  };
}
