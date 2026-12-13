import { expect, test } from 'vitest';
import { load } from './shared/load';

test('a shadowing function does not invoke the import', () => {
  function load(value: string) { return value.toUpperCase(); }
  expect(load('glaze')).toBe('GLAZE');
});
