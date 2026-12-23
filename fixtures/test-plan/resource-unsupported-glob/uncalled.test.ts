import { count } from './uncalled';
import { expect, test } from 'vitest';

test('uncalled', () => {
  expect(count).toBeDefined();
});
