import { query, type QueryExecutor } from "@example/db";

export async function importedLockRow(
  id: string,
  options: { query?: QueryExecutor },
) {
  return query(
    "SELECT id FROM accounts WHERE id = $1 FOR UPDATE",
    [id],
    options,
  );
}
