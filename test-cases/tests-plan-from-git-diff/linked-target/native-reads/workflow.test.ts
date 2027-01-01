import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
test('workflow', () => expect(readFileSync('.github/workflows/build.yml', 'utf8')).toContain('build'));
