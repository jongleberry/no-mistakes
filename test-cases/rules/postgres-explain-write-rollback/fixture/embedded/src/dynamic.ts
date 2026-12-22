import { getClient } from "@acme/db";

export async function dynamicCases(stmt: string, unknownSql: string, tableName: string) {
  const client = await getClient();
  await client.query(`EXPLAIN ANALYZE ${stmt}`);
  await client.query("EXPLAIN ANALYZE " + stmt);
  await client.query("EXPLAIN (ANALYZE $1) DELETE FROM sample_jobs WHERE id = 1", [true]);
  // Clean twins: dynamic SQL whose known part does NOT start with EXPLAIN stays quiet.
  await client.query(unknownSql);
  await client.query(`SELECT * FROM ${tableName}`);
}
