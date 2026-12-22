export {
  readOperation,
  lockOperation,
  readWithOptions,
  lockWithOptions,
} from "./helpers";
export { default as defaultReader } from "./helpers";

import type { QueryExecutor } from "@example/db";
import { lockOperation, readOperation } from "./helpers";

export async function forwardRead(
  key: string,
  membershipId: string,
  query: QueryExecutor,
) {
  return readOperation(key, membershipId, query);
}

export async function forwardLockOptions(
  key: string,
  opts: { tx: QueryExecutor },
) {
  const { tx } = opts;
  return lockOperation(key, tx);
}
