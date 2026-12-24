import { getClient } from "@acme/db";

export async function dynamicCases(stmt: string, unknownSql: string, tableName: string) {
  const client = await getClient();
  await client.query(`EXPLAIN ANALYZE ${stmt}`);
  await client.query("EXPLAIN ANALYZE " + stmt);
  await client.query("EXPLAIN (ANALYZE $1) DELETE FROM sample_jobs WHERE id = 1", [true]);
<<<<<<< HEAD
  // Nothing is known of the first one, so it is unread. The second starts with SELECT: quiet.
=======
  // Nothing is known of `unknownSql`, so it is unread. The `SELECT` stays quiet.
>>>>>>> origin/fix/9013-explain-word
  await client.query(unknownSql);
  await client.query(`SELECT * FROM ${tableName}`);
}
