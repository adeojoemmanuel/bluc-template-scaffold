import { DynamicModule, Module } from '@nestjs/common';
import { AppConfig } from './config/config';
import { ItemEventsConsumer } from './consumer/item-events.consumer';
import { ItemsModule } from './items/items.module';
import { KitModule } from './kit/kit.module';
import { ItemsGaugeWorker } from './worker/items-gauge.worker';

/**
 * Built from a validated config, so tests can pass their own
 * (see test/support/app.ts). Add your feature modules to `imports`.
 */
@Module({})
export class AppModule {
  static forRoot(config: AppConfig): DynamicModule {
    return {
      module: AppModule,
      imports: [KitModule.forRoot(config), ItemsModule],
      providers: [ItemEventsConsumer, ItemsGaugeWorker],
    };
  }
}
