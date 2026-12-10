import { load } from './broken';

function readItem(item: number) {
  return load(item);
}

export const fetchItem = (item: number) => readItem(item);
