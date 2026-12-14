import { expect, test } from 'vitest';
import { caption } from './captions';

async function load(name: string) {
  return import(`./${name}`);
}

test('loads the banner through a computed dynamic import', async () => {
  expect(caption('glaze')).toBe('Glaze');
  expect((await load('captions')).caption('kiln.banner')).toBe('Old banner');
});
