import { loadThen } from '../src/dynamic/then';
import { expect, test } from 'vitest';

test('then', () => {
  expect(loadThen).toBeDefined();
});
