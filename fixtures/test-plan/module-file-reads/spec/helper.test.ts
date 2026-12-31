import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { expect, test } from 'vitest';

const base = fileURLToPath(new URL('../', import.meta.url));

function load(name: string) {
  return readFileSync(`${base}/${name}`, 'utf8');
}

test('ink', () => {
  expect(load('palette.txt').trim()).toBe('teal');
});
