import { execute } from '@example/executor';
import { buildFilter } from '@queries/helper';

export async function run() {
  return execute(buildFilter());
}
