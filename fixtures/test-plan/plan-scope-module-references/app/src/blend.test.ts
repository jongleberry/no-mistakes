import { expect, test } from 'vitest';
import { blend } from './blend';

test('blend', () => {
  expect(blend()).toBeDefined();
});
