import { execute } from '@example/executor';
import { buildFilter } from '../lib/barrel';

export async function runExcluded() {
  return execute(buildFilter());
}
