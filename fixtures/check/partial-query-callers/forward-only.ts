import { persistEach } from './broken';

export function forward(items: number[], save: (item: number) => void) {
  return persistEach(items, save);
}
