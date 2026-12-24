import { five } from '../src/barrel/use-namespace';
import { expect, test } from 'vitest';

test('use-namespace', () => {
  expect(five()).toBeDefined();
});
