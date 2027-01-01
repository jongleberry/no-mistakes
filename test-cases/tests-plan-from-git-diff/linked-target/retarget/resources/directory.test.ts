import { readdirSync } from 'node:fs';
import { expect, test } from 'vitest';
test('lists files', () => expect(readdirSync('./alias')).toContain('input.json'));
