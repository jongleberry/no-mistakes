import { seven } from '../src/barrel/use-namespace-destructured';
import { expect, test } from 'vitest';

test('use-namespace-destructured', () => {
  expect(seven()).toBeDefined();
});
