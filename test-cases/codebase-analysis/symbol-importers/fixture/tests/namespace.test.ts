import { names } from '../src/static/namespace-whole';
import { expect, test } from 'vitest';

test('namespace', () => {
  expect(names).toBeDefined();
});
