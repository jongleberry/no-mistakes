import { read } from '@data-stores/psql';
import { resume } from './broken.mjs';

export async function visit(): Promise<void> {
  await read('SELECT 1');
  await resume();
}

export function unrelated() {
  return resume();
}
