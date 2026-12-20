import { cached } from '@fixture/cache';
import { load } from '../loaders.mjs';

export function handler() {
  return load();
}

export function protectedHandler() {
  return cached(async () => null);
}
