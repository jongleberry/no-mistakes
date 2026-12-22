import { getClient, write } from "@acme/db";

export async function unsafeModifyingCte() {
  await write(
    "EXPLAIN ANALYZE WITH removed AS (DELETE FROM sample_jobs WHERE id = 1 RETURNING id) SELECT * FROM removed",
  );
}

export async function cleanModifyingCte() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query(
      "EXPLAIN ANALYZE WITH removed AS (DELETE FROM sample_jobs WHERE id = 1 RETURNING id) SELECT * FROM removed",
    );
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeSelectInto() {
  await write("EXPLAIN ANALYZE SELECT id INTO temp_sample_jobs FROM sample_jobs");
}

export async function cleanSelectInto() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE SELECT id INTO temp_sample_jobs FROM sample_jobs");
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeCreateTableAs() {
  await write("EXPLAIN ANALYZE CREATE TABLE temp_sample_jobs AS SELECT id FROM sample_jobs");
}

export async function cleanCreateTableAs() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE CREATE TABLE temp_sample_jobs AS SELECT id FROM sample_jobs");
  } finally {
    await client.query("ROLLBACK");
  }
}
