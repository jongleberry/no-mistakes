import { shelf } from '../src/barrel/use-namespace-in-object';
import { expect, test } from 'vitest';

test('use-namespace-in-object', () => {
  expect(shelf).toBeDefined();
});
