import { loadUser } from '@fixture/cache';

export function handler() {
  return loadUser('viewer');
}
