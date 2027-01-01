import { globSync } from 'glob';
import { expect, test } from 'vitest';
test('wildcard', () => expect(globSync('alias/*.json').length).toBeGreaterThan(0));
