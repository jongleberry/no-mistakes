import fs from 'node:fs';
import { expect, test } from 'vitest';
const data = fs.readFileSync(new URL('./alias/data.json', import.meta.url), 'utf8');
const entries = fs.readdirSync('./alias');
const modUrl = new URL('./alias/price.js', import.meta.url);
test('resources', () => expect([data, entries, modUrl]).toBeDefined());
