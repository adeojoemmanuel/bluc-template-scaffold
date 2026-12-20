import { INestApplication, ValidationPipe } from '@nestjs/common';
import { DocumentBuilder, SwaggerModule } from '@nestjs/swagger';

/**
 * Applies the HTTP setup shared by main.ts and the tests: validation and
 * the OpenAPI document (Swagger UI at /swagger-ui, JSON at /swagger-ui-json).
 */
export function configureApp(app: INestApplication): INestApplication {
  app.useGlobalPipes(
    new ValidationPipe({
      whitelist: true,
      forbidNonWhitelisted: true,
      transform: true,
    }),
  );

  const document = SwaggerModule.createDocument(
    app,
    new DocumentBuilder()
      .setTitle('template-service')
      .setDescription('Bluchain NestJS service template')
      .setVersion(process.env.npm_package_version ?? '0.1.0')
      .addApiKey({ type: 'apiKey', in: 'header', name: 'X-API-KEY' }, 'ApiKeyAuth')
      .build(),
  );
  SwaggerModule.setup('swagger-ui', app, document);

  app.enableShutdownHooks();
  return app;
}
