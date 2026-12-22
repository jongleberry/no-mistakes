import { write, getClient } from "@acme/db";

export async function unsafeStringLiteral() {
  await write("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 1");
}

export async function cleanStringLiteral() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 1");
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeTemplateLiteral(id: number) {
  await write(`EXPLAIN ANALYZE UPDATE sample_jobs SET status = 'done' WHERE id = ${id}`);
}

export async function cleanTemplateLiteral(id: number) {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query(`EXPLAIN ANALYZE UPDATE sample_jobs SET status = 'done' WHERE id = ${id}`);
  } finally {
    await client.query("ROLLBACK");
  }
}

const INSERT_PLAN = "EXPLAIN ANALYZE INSERT INTO sample_jobs (id) VALUES (42)";

export async function unsafeConstQuery() {
  await write(INSERT_PLAN);
}

export async function cleanConstQuery() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query(INSERT_PLAN);
  } finally {
    await client.query("ROLLBACK");
  }
}
