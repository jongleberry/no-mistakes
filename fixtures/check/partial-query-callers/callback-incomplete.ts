// no-mistakes-disable-file query-reached-per-item: pending batch API
import { runBatch } from './batch';
import { fetchItem } from './helper';

export function run(items: number[]) {
  return runBatch(items, fetchItem);
}
