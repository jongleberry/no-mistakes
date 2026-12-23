import { unclosedClass } from './rejected';
import { expect, test } from 'vitest';

test('rejected', () => {
  expect(unclosedClass).toBeDefined();
});
