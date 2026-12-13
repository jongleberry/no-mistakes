import { execute } from '@example/db';
import { sharedShapeQuery } from './helper';

export function runImported() {
  execute(sharedShapeQuery()); execute(sharedShapeQuery());
}
