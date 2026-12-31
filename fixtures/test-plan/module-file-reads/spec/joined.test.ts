import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { expect, test } from 'vitest';
import { join } from 'node:path';

const base = fileURLToPath(new URL('../', import.meta.url));

test('default swatch', () => {
  expect(readFileSync(join(base, 'palette.txt'), 'utf8')).toContain('teal');
});
