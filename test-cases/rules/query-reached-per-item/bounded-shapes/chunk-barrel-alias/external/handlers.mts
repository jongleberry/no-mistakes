import { Queue } from '../barrel.mjs';
import { Queue as Configured } from '../handlers.mjs';

export function dispatch(items: string[]) {
  for (const item of items) Queue.enqueue(item);
  for (const item of items) Queue.sendBatch([item]);
  for (const item of items) Configured.enqueue(item);
  for (const item of items) Configured.sendBatch([item]);
}
