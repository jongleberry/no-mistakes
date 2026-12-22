import { getClient } from "@acme/db";

export async function unsafeConditionalBegin(useTx: boolean) {
  const client = await getClient();
  if (useTx) {
    await client.query("BEGIN");
  }
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 20");
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeConditionalRollback(shouldRollback: boolean) {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 21");
  } finally {
    if (shouldRollback) {
      await client.query("ROLLBACK");
    }
  }
}

export async function unsafeReassignedClient() {
  let client = await getClient();
  const replacement = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 22");
    client = replacement;
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeNestedCallback(items: number[]) {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    items.forEach(async () => {
      await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 23");
    });
  } finally {
    await client.query("ROLLBACK");
  }
}
