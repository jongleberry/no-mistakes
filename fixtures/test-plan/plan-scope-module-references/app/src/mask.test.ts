import { expect, test } from 'vitest';
import { mask } from './mask';

test('mask', () => {
  expect(mask()).toBeDefined();
});
