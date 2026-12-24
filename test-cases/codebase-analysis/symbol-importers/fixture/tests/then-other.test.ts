import { loadThenTax } from '../src/dynamic/then-other';
import { expect, test } from 'vitest';

test('then-other', () => {
  expect(loadThenTax).toBeDefined();
});
