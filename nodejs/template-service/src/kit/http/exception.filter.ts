import { ArgumentsHost, Catch, ExceptionFilter, HttpException, HttpStatus, Logger } from '@nestjs/common';
import type { Response } from 'express';
import { Prisma } from '../../generated/prisma/client';
import { err } from './response';

/**
 * Turns every thrown error into the standard envelope with the right status.
 *
 * - `HttpException` (NotFoundException, ConflictException, ...) keeps its
 *   status and message.
 * - Prisma's unique violation becomes 409 and "record not found" becomes 404.
 * - Anything else is a 500. Its details are logged and never sent to the caller.
 */
@Catch()
export class ApiExceptionFilter implements ExceptionFilter {
  private readonly logger = new Logger('http');

  catch(exception: unknown, host: ArgumentsHost): void {
    const res = host.switchToHttp().getResponse<Response>();
    const { status, message } = this.describe(exception);

    if (status >= 500) {
      const req = host.switchToHttp().getRequest<{ method: string; url: string }>();
      this.logger.error(
        `${req.method} ${req.url} failed: ${exception instanceof Error ? exception.message : String(exception)}`,
        exception instanceof Error ? exception.stack : undefined,
      );
    }
    res.status(status).json(err(message));
  }

  private describe(exception: unknown): { status: number; message: string } {
    if (exception instanceof HttpException) {
      return { status: exception.getStatus(), message: httpMessage(exception) };
    }
    if (exception instanceof Prisma.PrismaClientKnownRequestError) {
      if (exception.code === 'P2002') return { status: HttpStatus.CONFLICT, message: 'Resource already exists' };
      if (exception.code === 'P2025') return { status: HttpStatus.NOT_FOUND, message: 'Resource not found' };
      return { status: HttpStatus.INTERNAL_SERVER_ERROR, message: 'Internal database error' };
    }
    return { status: HttpStatus.INTERNAL_SERVER_ERROR, message: 'Internal server error' };
  }
}

/** ValidationPipe reports a list of messages; join them into one string. */
function httpMessage(e: HttpException): string {
  if (e.getStatus() >= 500) return 'Internal server error';
  const body = e.getResponse();
  if (typeof body === 'string') return body;
  const message = (body as { message?: unknown }).message;
  if (Array.isArray(message)) return message.join('; ');
  if (typeof message === 'string') return message;
  return e.message;
}
