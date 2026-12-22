import { getClient } from "@acme/db";

export async function unsafeObjectArg() {
  const client = await getClient();
  await client.query({
    text: "EXPLAIN ANALYZE MERGE INTO sample_jobs AS j USING (VALUES (1)) AS s(id) ON j.id = s.id WHEN MATCHED THEN DELETE",
  });
}

export async function cleanObjectArg() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query({
      text: "EXPLAIN ANALYZE MERGE INTO sample_jobs AS j USING (VALUES (1)) AS s(id) ON j.id = s.id WHEN MATCHED THEN DELETE",
    });
  } finally {
    await client.query("ROLLBACK");
  }
}
