// no-mistakes-disable-file query-reached-per-item: pending batch API
import { query } from '@db';
import { runForwarded } from './forwarding-batch';

export function run(items: number[]) {
  return runForwarded(items, (item) => item + 1, (item) => { query(item); });
}
