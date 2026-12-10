// no-mistakes-disable-file query-reached-per-item: stale callback exception
import { runBatch } from './batch';

export function run(items: number[]) {
  return runBatch(items, (item) => item + 1);
}
