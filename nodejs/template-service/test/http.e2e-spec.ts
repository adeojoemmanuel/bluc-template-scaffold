import { INestApplication } from '@nestjs/common';
import type { App } from 'supertest/types';
import request from 'supertest';
import { API_KEY, createTestApp } from './support/app';

describe('HTTP API', () => {
  let app: INestApplication<App>;

  beforeAll(async () => {
    ({ app } = await createTestApp());
  });

  afterAll(async () => {
    await app.close();
  });

  const api = () => request(app.getHttpServer());

  describe('probes and metrics', () => {
    it.each(['/health', '/livez'])('%s is 200', async (path) => {
      await api().get(path).expect(200, { status: 'ok' });
    });

    it.each(['/ready', '/readyz'])('%s reports each check', async (path) => {
      const res = await api().get(path).expect(200);
      expect(res.body).toEqual({ status: 'ready', checks: { postgres: 'ok' } });
    });

    it('/metrics serves Prometheus text with request counters', async () => {
      await api().get('/health');
      const res = await api().get('/metrics').expect(200);
      expect(res.headers['content-type']).toContain('text/plain');
      expect(res.text).toContain('http_requests_total{method="GET",route="/health"');
    });

    it('serves the OpenAPI document', async () => {
      const res = await api().get('/swagger-ui-json').expect(200);
      expect(Object.keys(res.body.paths)).toEqual(expect.arrayContaining(['/api/v1/items', '/api/v1/items/{id}']));
    });
  });

  describe('auth', () => {
    it('rejects a missing key with the error envelope', async () => {
      await api().get('/api/v1/items').expect(401, { success: false, error: 'Missing or invalid API key' });
    });

    it('rejects a wrong key', async () => {
      await api().get('/api/v1/items').set('X-API-KEY', 'wrong').expect(401);
    });

    it('accepts a bearer token', async () => {
      await api().get('/api/v1/items').set('Authorization', `Bearer ${API_KEY}`).expect(200);
    });
  });

  describe('items', () => {
    const authed = () => ({ 'X-API-KEY': API_KEY });

    it('creates, gets and lists items', async () => {
      const created = await api()
        .post('/api/v1/items')
        .set(authed())
        .send({ name: '  first  ', description: 'one' })
        .expect(201);
      expect(created.body).toEqual({
        success: true,
        data: { id: expect.any(String), name: 'first', description: 'one', created_at: expect.any(String) },
      });

      const id = created.body.data.id as string;
      await api().get(`/api/v1/items/${id}`).set(authed()).expect(200, created.body);

      await api().post('/api/v1/items').set(authed()).send({ name: 'second' }).expect(201);
      const page = await api().get('/api/v1/items?page=1&per_page=1').set(authed()).expect(200);
      expect(page.body.data).toMatchObject({ total: 2, page: 1, per_page: 1, items: [{ name: 'second' }] });
    });

    it('returns 409 for a duplicate name', async () => {
      await api().post('/api/v1/items').set(authed()).send({ name: 'dup' }).expect(201);
      await api()
        .post('/api/v1/items')
        .set(authed())
        .send({ name: 'dup' })
        .expect(409, { success: false, error: 'Resource already exists' });
    });

    it.each([
      [{ name: '   ' }, 'name must not be empty'],
      [{}, 'name must not be empty'],
      [{ name: 'x', extra: 1 }, 'property extra should not exist'],
    ])('returns 400 for %j', async (body, message) => {
      const res = await api().post('/api/v1/items').set(authed()).send(body).expect(400);
      expect(res.body.success).toBe(false);
      expect(res.body.error).toContain(message);
    });

    it('returns 404 for an unknown id', async () => {
      await api()
        .get('/api/v1/items/00000000-0000-4000-8000-000000000000')
        .set(authed())
        .expect(404, { success: false, error: 'item 00000000-0000-4000-8000-000000000000 not found' });
    });

    it('returns 400 for a malformed id', async () => {
      await api().get('/api/v1/items/not-a-uuid').set(authed()).expect(400);
    });

    it('clamps pagination', async () => {
      const res = await api().get('/api/v1/items?page=0&per_page=500').set(authed()).expect(200);
      expect(res.body.data).toMatchObject({ page: 1, per_page: 100 });
    });
  });
});
