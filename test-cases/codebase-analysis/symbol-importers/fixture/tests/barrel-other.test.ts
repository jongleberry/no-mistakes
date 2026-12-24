import { tax } from '../src/barrel';
import { expect, test } from 'vitest';

test('barrel-other', () => {
  expect(tax).toBeDefined();
});
