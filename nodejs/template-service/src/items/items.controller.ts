import { Body, Controller, Get, HttpCode, Param, ParseUUIDPipe, Post, Query, UseGuards } from '@nestjs/common';
import {
  ApiBadRequestResponse,
  ApiConflictResponse,
  ApiCreatedResponse,
  ApiExtraModels,
  ApiNotFoundResponse,
  ApiOkResponse,
  ApiSecurity,
  ApiTags,
  ApiUnauthorizedResponse,
  getSchemaPath,
} from '@nestjs/swagger';
import { ApiKeyGuard } from '../kit/http/api-key.guard';
import {
  ApiErrorResponse,
  ApiResponse,
  ok,
  paginated,
  PaginatedResponse,
  PaginationQuery,
  paging,
} from '../kit/http/response';
import { CreateItemRequest, ItemDto } from './dto/item.dto';
import { ItemsService } from './items.service';

const envelope = (data: object) => ({
  type: 'object',
  properties: { success: { type: 'boolean', example: true }, data },
});

@ApiTags('Items')
@ApiSecurity('ApiKeyAuth')
@ApiExtraModels(ItemDto)
@ApiUnauthorizedResponse({ description: 'Missing or invalid API key', type: ApiErrorResponse })
@UseGuards(ApiKeyGuard)
@Controller('api/v1/items')
export class ItemsController {
  constructor(private readonly items: ItemsService) {}

  @Post()
  @HttpCode(201)
  @ApiCreatedResponse({ description: 'Item created', schema: envelope({ $ref: getSchemaPath(ItemDto) }) })
  @ApiBadRequestResponse({ description: 'Invalid request', type: ApiErrorResponse })
  @ApiConflictResponse({ description: 'An item with this name exists', type: ApiErrorResponse })
  async create(@Body() req: CreateItemRequest): Promise<ApiResponse<ItemDto>> {
    const item = await this.items.create(req.name, req.description);
    return ok(ItemDto.from(item));
  }

  @Get()
  @ApiOkResponse({
    description: 'A page of items, newest first',
    schema: envelope({
      type: 'object',
      properties: {
        items: { type: 'array', items: { $ref: getSchemaPath(ItemDto) } },
        total: { type: 'integer', example: 10 },
        page: { type: 'integer', example: 1 },
        per_page: { type: 'integer', example: 20 },
      },
    }),
  })
  async list(@Query() query: PaginationQuery): Promise<ApiResponse<PaginatedResponse<ItemDto>>> {
    const { page, perPage, offset } = paging(query);
    const { rows, total } = await this.items.list(perPage, offset);
    return ok(
      paginated(
        rows.map((r) => ItemDto.from(r)),
        total,
        page,
        perPage,
      ),
    );
  }

  @Get(':id')
  @ApiOkResponse({ description: 'The item', schema: envelope({ $ref: getSchemaPath(ItemDto) }) })
  @ApiNotFoundResponse({ description: 'No such item', type: ApiErrorResponse })
  async get(@Param('id', new ParseUUIDPipe()) id: string): Promise<ApiResponse<ItemDto>> {
    return ok(ItemDto.from(await this.items.get(id)));
  }
}
