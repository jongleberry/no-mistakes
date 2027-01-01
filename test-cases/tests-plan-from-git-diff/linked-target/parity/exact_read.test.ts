import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
test('exact', () => expect(readFileSync('./alias/data.json', 'utf8')).toContain('ok'));
