import { sendBatch, sendParcel } from './factory.mjs';

export function send(items: string[]) {
  for (const item of items) sendParcel(item);
  for (const item of items) sendBatch([item]);
}
