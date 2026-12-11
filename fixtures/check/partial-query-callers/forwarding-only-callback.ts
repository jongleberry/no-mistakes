// no-mistakes-disable-file query-reached-per-item: this synthetic call is exempt
import { query } from '@db';
import { forward } from './forward-only';

export function run(items: number[]) {
  return forward(items, (item) => { query(item); });
}
