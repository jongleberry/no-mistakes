import { expect, test } from 'vitest';
import { catalog00 } from './index';

test('lists the first catalog', () => {
  expect(catalog00).toHaveLength(25);
});
