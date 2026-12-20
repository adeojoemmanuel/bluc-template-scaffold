import { DynamicModule, Global, MiddlewareConsumer, Module, NestModule, Provider } from '@nestjs/common';
import { APP_FILTER } from '@nestjs/core';
import { APP_CONFIG, AppConfig } from '../config/config';
import { EventPublisher, KafkaPublisher, LogPublisher } from '../events/events';
import { PrismaService } from './db/prisma.service';
import { ProbesController } from './health/probes.controller';
import { READINESS_CHECKS, ReadinessCheck } from './health/readiness';
import { ApiKeyGuard } from './http/api-key.guard';
import { ApiExceptionFilter } from './http/exception.filter';
import { createKafka, KafkaProducer } from './kafka/kafka';
import { HttpMetricsMiddleware, MetricsController } from './metrics/metrics';
import { ShutdownState } from './shutdown';

/** Injection token for the shared kafkajs client; `null` when KAFKA_BROKERS is unset. */
export const KAFKA = Symbol('KAFKA');

/**
 * The service runtime: config, Postgres, Kafka, events, probes, metrics,
 * errors, auth and shutdown. Global, so feature modules inject from it
 * without importing it.
 */
@Global()
@Module({})
export class KitModule implements NestModule {
  static forRoot(config: AppConfig): DynamicModule {
    const providers: Provider[] = [
      { provide: APP_CONFIG, useValue: config },
      { provide: APP_FILTER, useClass: ApiExceptionFilter },
      PrismaService,
      ShutdownState,
      ApiKeyGuard,
      { provide: KAFKA, useValue: config.kafka ? createKafka(config.kafka) : null },
      {
        provide: KafkaProducer,
        inject: [KAFKA],
        useFactory: (kafka: ReturnType<typeof createKafka> | null) => (kafka ? new KafkaProducer(kafka) : null),
      },
      {
        provide: EventPublisher,
        inject: [KafkaProducer],
        useFactory: (producer: KafkaProducer | null) => (producer ? new KafkaPublisher(producer) : new LogPublisher()),
      },
      {
        provide: READINESS_CHECKS,
        inject: [PrismaService, KafkaProducer],
        useFactory: (...checks: (ReadinessCheck | null)[]) => checks.filter((c): c is ReadinessCheck => c !== null),
      },
    ];

    return {
      module: KitModule,
      controllers: [ProbesController, MetricsController],
      providers,
      exports: [APP_CONFIG, PrismaService, ShutdownState, ApiKeyGuard, KAFKA, KafkaProducer, EventPublisher],
    };
  }

  configure(consumer: MiddlewareConsumer): void {
    consumer.apply(HttpMetricsMiddleware).forRoutes('*path');
  }
}
