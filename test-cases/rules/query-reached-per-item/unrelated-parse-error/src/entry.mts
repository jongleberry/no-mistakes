import { read } from '@sample/storage';

function forEachKey(keys: number[], apply: (key: number) => number) {
  for (const key of keys) apply(key);
}

export function scan(keys: number[]) {
  forEachKey(keys, read);
}

export function readAll(keys: number[]) {
  for (const key of keys) read(key);
}
