import { readFileSync } from 'node:fs';
import { test } from 'vitest';
test('read', () => readFileSync('./alias/price.txt'));
