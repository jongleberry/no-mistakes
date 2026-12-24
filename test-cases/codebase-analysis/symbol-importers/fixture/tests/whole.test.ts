import { loadModule } from '../src/dynamic/whole';
import { expect, test } from 'vitest';

test('whole', () => {
  expect(loadModule).toBeDefined();
});
