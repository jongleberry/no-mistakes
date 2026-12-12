import { sendOne, sendBatch } from '../relative.mjs';

export function dispatch(items: string[]) {
  for (const item of items) sendOne(item);
  for (const item of items) sendBatch([item]);
}
