import type { Hono } from 'hono';

export function registerHealth(app: Hono) {
  app.basePath('/').get('/', c => c.text('ok'));
}
