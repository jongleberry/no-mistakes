import { persistEach } from './broken';

function persist(items: number[], save: (item: number) => void) {
  persistEach(items, save);
}

export function runForwarded(
  items: number[],
  format: (item: number) => number,
  save: (item: number) => void,
) {
  persist(items, save);
  return items.map((item) => format(item));
}
