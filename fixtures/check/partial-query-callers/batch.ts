import { load } from './broken';

export function runBatch(items: number[], visit: (item: number) => number) {
  load(0);
  return items.map((item) => visit(item));
}
