import { Queue } from '../barrel.mjs';
import { Queue as Configured } from '../handlers.mjs';

export function dispatch(items: string[]) {
  for (const item of items) Queue.enqueue(item);
  for (const item of items) Queue.sendBatch([item]);
  for (const item of items) Configured.enqueue(item);
  for (const item of items) Configured.sendBatch([item]);
}

import { Standard } from '../handlers.mjs';
import { Alias, Separate } from '../barrel.mjs';

export function inherited(items: string[]) {
  for (const item of items) Standard.enqueue(item);
  for (const item of items) Alias.enqueue(item);
  for (const item of items) Separate.enqueue(item);
  for (const item of items) Standard.sendBatch([item]);
  for (const item of items) Alias.sendBatch([item]);
  for (const item of items) Separate.sendBatch([item]);
}
