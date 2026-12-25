import { query, type QueryExecutor } from "@example/db";

export async function archiveItem(id: string, tx: QueryExecutor) {
  await query("UPDATE items SET archived = true WHERE id = $1", [id], { query: tx });
}

export async function archiveWithOptions(
  id: string,
  opts: { query: QueryExecutor },
) {
  await query("UPDATE items SET archived = true WHERE id = $1", [id], opts);
}

export async function clobberQuery(tx: QueryExecutor) {
  tx.query = async () => [];
}

export async function clobberOptionsQuery(opts: { query: QueryExecutor }) {
  opts.query.query = async () => [];
}

export async function returnTransaction(tx: QueryExecutor) {
  return tx;
}
