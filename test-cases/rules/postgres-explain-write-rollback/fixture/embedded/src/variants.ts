import { getClient, write } from "@acme/db";

export async function unsafeConditionalVariant(deleteMode: boolean) {
  await write(
    deleteMode
      ? "EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 40"
      : "SELECT 1",
  );
}

export async function cleanConditionalVariant(deleteMode: boolean) {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query(
      deleteMode
        ? "EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 40"
        : "SELECT 1",
    );
  } finally {
    await client.query("ROLLBACK");
  }
}
