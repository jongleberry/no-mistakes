import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { expect, test } from 'vitest';

const base = fileURLToPath(new URL('../', import.meta.url));

test('theme', () => {
  expect(readFileSync(`${base}/palette.txt`, 'utf8').trim()).toBe('teal');
});
