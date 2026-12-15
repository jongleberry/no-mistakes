import { readFileSync } from 'node:fs';

export function countChecks() {
  const checks = [
    () => readFileSync('resources/exported-object-unused.txt', 'utf8'),
    () => readFileSync(process.env.UNCALLED_CLOSURE_PATH ?? '', 'utf8'),
  ];
  return checks.length;
}

export function inlineLength() {
  return [() => readFileSync('resources/exported-default-nested-unused.txt', 'utf8')].length;
}

export function discardedClosure() {
  () => readFileSync('resources/eager-deferred-method.txt', 'utf8');
  return 1;
}

export const api = {
  count: [() => readFileSync('resources/exported-object-unused.txt', 'utf8')].length,
};

export function makeLoader() {
  return () => readFileSync('resources/eager-object.txt', 'utf8');
}

export function makeLoaders() {
  const loaders = [() => readFileSync('resources/eager-static-field.txt', 'utf8')];
  return loaders;
}

declare function runWith(cb: () => string): string;

export function runCallback() {
  return runWith(() => readFileSync('resources/button.txt', 'utf8'));
}
