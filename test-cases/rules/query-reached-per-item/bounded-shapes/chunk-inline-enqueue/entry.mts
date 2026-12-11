import { enqueueChunk } from './queue-target.mjs';

export async function run(ids: string[]) {
  for (let i = 0; i < ids.length; i += 100) {
    await enqueueChunk(ids.slice(i, i + 100));
  }
}
