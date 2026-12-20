import { Module } from '@nestjs/common';
import { ItemsController } from './items.controller';
import { ItemsRepository, PrismaItemsRepository } from './items.repository';
import { ItemsService } from './items.service';

/** Example feature. Replace it with your service's domain. */
@Module({
  controllers: [ItemsController],
  providers: [ItemsService, { provide: ItemsRepository, useClass: PrismaItemsRepository }],
  exports: [ItemsService, ItemsRepository],
})
export class ItemsModule {}
