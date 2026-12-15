import { readFileSync } from 'node:fs';

export function countChecks() {
  const checks = [() => readFileSync('private/uncalled.txt', 'utf8')];
  return checks.length;
}

export function makeLoader() {
  return () => readFileSync('private/escaped.txt', 'utf8');
}
