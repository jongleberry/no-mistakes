import { expect, test } from 'vitest';

test('loader', async () => {
  const { taxLater } = await import('../src/dynamic/loader');
  expect(await taxLater()).toBeDefined();
});
