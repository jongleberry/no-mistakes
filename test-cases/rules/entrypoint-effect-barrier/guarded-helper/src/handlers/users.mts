import { cached } from '@fixture/cache';

export function handler() {
  return cached('viewer');
}
