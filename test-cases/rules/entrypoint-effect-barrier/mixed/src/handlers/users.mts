import { cached } from '@fixture/cache';
import { readUser } from '@fixture/db';

export async function handler() {
  const loader = () => readUser('viewer');
  await cached('viewer', loader);
  return loader();
}
