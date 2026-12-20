import { ApiProperty, ApiPropertyOptional } from '@nestjs/swagger';
import { Transform } from 'class-transformer';
import { IsNotEmpty, IsOptional, IsString, MaxLength } from 'class-validator';
import type { Item } from '../items.repository';

const trim = ({ value }: { value: unknown }) => (typeof value === 'string' ? value.trim() : value);

export class CreateItemRequest {
  @ApiProperty({ example: 'first item', maxLength: 200 })
  @Transform(trim)
  @IsString()
  @IsNotEmpty({ message: 'name must not be empty' })
  @MaxLength(200)
  name!: string;

  @ApiPropertyOptional({ example: 'an example item', maxLength: 2000 })
  @IsOptional()
  @IsString()
  @MaxLength(2000)
  description?: string;
}

/** What the API returns for an item. snake_case on the wire, like the Rust template. */
export class ItemDto {
  @ApiProperty({ format: 'uuid' })
  id!: string;

  @ApiProperty({ example: 'first item' })
  name!: string;

  @ApiProperty({ type: String, nullable: true, example: 'an example item' })
  description!: string | null;

  @ApiProperty({ format: 'date-time' })
  created_at!: string;

  static from(item: Item): ItemDto {
    return {
      id: item.id,
      name: item.name,
      description: item.description,
      created_at: item.createdAt.toISOString(),
    };
  }
}
