import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import { normalize } from '@fixture/dual-catalog';
import { caption } from './captions';

test('the Node require condition exposes the changed catalog', () => {
  expect(normalize(caption('glaze'))).toBe('Glaze');
  const raw = JSON.parse(readFileSync(require.resolve('@fixture/dual-catalog'), 'utf8'));
  expect(raw['kiln.banner']).toBe('Old banner');
});
