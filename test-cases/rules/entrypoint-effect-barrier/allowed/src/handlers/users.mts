import { cachedUser } from '@fixture/cache';
import { readUser } from '@fixture/db';

export async function personalizedHandler() {
  return readUser('viewer');
}

export async function cachedHandler() {
  return cachedUser('cached');
}
