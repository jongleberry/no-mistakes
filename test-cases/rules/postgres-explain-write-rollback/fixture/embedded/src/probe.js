import { write, getClient } from "@acme/db";

export async function unsafeJsWrite() {
  await write("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 30");
}

export async function cleanJsWrite() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 30");
  } finally {
    await client.query("ROLLBACK");
  }
}
