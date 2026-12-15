import { readFileSync } from 'node:fs';

export function runImmediate() {
  return (() => readFileSync('resources/page.txt', 'utf8'))();
}
