import 'dotenv/config';
import 'reflect-metadata';
import { ConsoleLogger, LogLevel } from '@nestjs/common';
import { NestFactory } from '@nestjs/core';
import type { Server } from 'node:http';
import { AppModule } from './app.module';
import { AppConfig, loadConfig } from './config/config';
import { configureApp } from './setup';

const LEVELS: LogLevel[] = ['fatal', 'error', 'warn', 'log', 'debug', 'verbose'];

async function bootstrap(): Promise<void> {
  let config: AppConfig;
  try {
    config = loadConfig();
  } catch (e) {
    console.error(e instanceof Error ? e.message : e);
    process.exit(1);
  }

  const logger = new ConsoleLogger('template-service', {
    json: config.log.json,
    logLevels: LEVELS.slice(0, LEVELS.indexOf(config.log.level) + 1),
  });

  const app = configureApp(await NestFactory.create(AppModule.forRoot(config), { logger }));

  const server = app.getHttpServer() as Server;
  server.requestTimeout = config.http.requestTimeoutMs;
  // Longer than a typical load balancer idle timeout, so the LB closes idle connections first.
  server.keepAliveTimeout = 65_000;

  await app.listen(config.http.port, '0.0.0.0');
  logger.log(`listening on :${config.http.port} (Swagger UI at /swagger-ui)`);
}

void bootstrap();
