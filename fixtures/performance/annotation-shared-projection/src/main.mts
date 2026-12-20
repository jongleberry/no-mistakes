import { query } from "@bench/db";
import sql from "sql-template-strings";

export function run() {
  const named = sql`/* named_read */ SELECT 1`;
  const plain = sql`SELECT 2`;
  const shared = { named, plain, read: () => named };
  const pair = { left: shared, right: shared };
  query((pair.left, named));
  query((pair.right, plain));
  query((pair.right.read, named));
}
