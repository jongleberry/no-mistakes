import { globSync } from 'glob';
import { expect, test } from 'vitest';
test('wildcard', () => expect(globSync('ali*/*.json').length).toBeGreaterThan(0));
