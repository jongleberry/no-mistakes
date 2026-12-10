// no-mistakes-disable-file query-reached-per-item: pending batch API
import { load } from './broken';

export function run(items: number[]) {
  return items.map((item) => load(item));
}
