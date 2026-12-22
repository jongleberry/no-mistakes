import { beginTransaction, query, type QueryExecutor } from "@example/db";
import { importedLockRow } from "./helpers";

async function lockRow(id: string, options: { query?: QueryExecutor }) {
  return query(
    "SELECT id FROM accounts WHERE id = $1 FOR UPDATE",
    [id],
    options,
  );
}

async function maybeLockRow(
  id: string,
  flag: boolean,
  options: { query?: QueryExecutor },
) {
  return query(
    flag
      ? "SELECT id FROM accounts WHERE id = $1 FOR UPDATE"
      : "SELECT id FROM accounts WHERE id = $1",
    [id],
    options,
  );
}

export async function run(id: string, dynamicFlag: boolean) {
  await using tx = await beginTransaction();
  await lockRow(id, { query: tx });
  await maybeLockRow(id, true, { query: tx });
  await maybeLockRow(id, false, { query: tx });
  await maybeLockRow(id, dynamicFlag, { query: tx });
  await importedLockRow(id, { query: tx });
  const options = { query: tx };
  await lockRow(id, options);
  await importedLockRow(id, options);
}
