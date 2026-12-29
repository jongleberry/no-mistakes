import { getClient } from "@acme/db";

const client = await getClient();
await client.query("BEGIN");
try {
  await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = $1", [42]);
} finally {
  await client.query("ROLLBACK");
}
