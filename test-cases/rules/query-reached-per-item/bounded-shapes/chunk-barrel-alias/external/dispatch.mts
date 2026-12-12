import { sendOne, sendBatch } from '../relative.mjs';

export function dispatch(items: string[]) {
  for (const item of items) sendOne(item);
  for (const item of items) sendBatch([item]);
}

import { submitOne, submitBatch } from '../index.mjs';

export function submit(items: string[]) {
  for (const item of items) submitOne(item);
  for (const item of items) submitBatch([item]);
}

import { Queue } from '../relative.mjs';

export function dispatchStatic(items: string[]) {
  for (const item of items) Queue.enqueue(item);
  for (const item of items) Queue.sendBatch([item]);
}
