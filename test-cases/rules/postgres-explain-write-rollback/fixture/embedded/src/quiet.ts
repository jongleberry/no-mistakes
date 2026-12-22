import { write } from "@acme/db";

export async function quietPlans() {
  await write("EXPLAIN DELETE FROM sample_jobs WHERE id = 1");
  await write("EXPLAIN (ANALYZE false) DELETE FROM sample_jobs WHERE id = 1");
  await write("EXPLAIN ANALYZE SELECT id FROM sample_jobs WHERE id = 1");
}
