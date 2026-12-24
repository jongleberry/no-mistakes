import { oneTax } from '../src/barrel/use-star-other';
import { expect, test } from 'vitest';

test('star-other', () => {
  expect(oneTax).toBeDefined();
});
