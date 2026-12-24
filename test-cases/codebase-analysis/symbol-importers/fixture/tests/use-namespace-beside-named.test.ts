import { gross } from '../src/barrel/use-namespace-beside-named';
import { expect, test } from 'vitest';

test('use-namespace-beside-named', () => {
  expect(gross(1)).toBeDefined();
});
