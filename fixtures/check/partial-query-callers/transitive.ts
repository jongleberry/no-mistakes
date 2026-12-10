// no-mistakes-disable-file query-reached-per-item: pending batch API
import { fetchItem } from './helper';

export function run(items: number[]) {
  return items.map((item) => fetchItem(item));
}
