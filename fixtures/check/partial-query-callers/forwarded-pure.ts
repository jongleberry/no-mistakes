// no-mistakes-disable-file query-reached-per-item: stale callback exception
import { runForwarded } from './forwarding-batch';

export function run(items: number[]) {
  return runForwarded(items, (item) => item + 1, (item) => item * 2);
}
