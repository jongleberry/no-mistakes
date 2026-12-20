import { cached } from '@fixture/cache';
import { readUser } from '@fixture/db';

const load = () => readUser('viewer');

export function protectedRead() {
  return cached(load);
}

function run(loader: () => Promise<unknown>) {
  return loader();
}

export function backgroundJob() {
  return run(load);
}
