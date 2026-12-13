import { execute } from '@example/executor';
import { buildFilter } from '../lib/helper';

export async function run() {
  return execute(buildFilter());
}
