import { query } from '@db';
import { forward } from './forward-only';

export function run(items: number[]) {
  return forward(items, (item) => { query(item); });
}
