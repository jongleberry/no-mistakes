import { globSync } from 'glob';
import { expect, test } from 'vitest';
test('wildcard-inner', () => expect(globSync('packages/*/config.json').length).toBeGreaterThan(0));
