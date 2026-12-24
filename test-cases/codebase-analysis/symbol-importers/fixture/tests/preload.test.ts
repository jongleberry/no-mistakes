import { preloaded } from '../src/dynamic/preload';
import { expect, test } from 'vitest';

test('preload', () => {
  expect(preloaded).toBeDefined();
});
