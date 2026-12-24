import { query, getClient } from "@example/db";
import { statement, tail } from "@example/sql";
import { log } from "@example/log";
import sql from "sql-template-strings";

const SELECT_JOB = "SELECT id FROM jobs WHERE id = $1";

export async function staticObjects(id: string) {
  const client = await getClient();
  await client.query({ text: "SELECT id FROM jobs WHERE id = $1", values: [id] });
  const request = { text: SELECT_JOB, values: [id] };
  await client.query(request);
  await client.query({ text: "UPDATE jobs SET state = $1", values: [id] });
  await query({ text: "SELECT id FROM jobs WHERE id = $1", values: [id] });
  await query({ text: `INSERT INTO jobs (id) VALUES ($1)`, values: [id] });
}

export async function loopedWith(ids: string[]) {
  const statement = sql`WITH recent AS (SELECT id FROM jobs) SELECT id FROM recent WHERE true`;
  for (const id of ids) statement.append(sql` AND id <> ${id}`);
  await query(statement);
}

export async function optionalWith(a: boolean, b: boolean, c: boolean, d: boolean, e: boolean) {
  const statement = sql`WITH recent AS (SELECT id FROM jobs) SELECT id FROM recent WHERE true`;
  if (a) statement.append(" AND a");
  if (b) statement.append(" AND b");
  if (c) statement.append(" AND c");
  if (d) statement.append(" AND d");
  if (e) statement.append(" AND e");
  await query(statement);
}

export async function cannotWriteColumns(tables: string[], value: number, name: string) {
  await query(`TRUNCATE ${tables.join(", ")}`);
  await query(`SET LOCAL statement_timeout = ${value}`);
  await query(`DROP TABLE IF EXISTS ${name}`);
  await query(`REFRESH MATERIALIZED VIEW ${name}`);
}

export async function mayExplain(flag: boolean, id: string) {
  await query({ text: "EXPLAIN ANALYZE DELETE FROM jobs", values: [] });
  await query(flag ? "SELECT 1" : `EXPLAIN ANALYZE DELETE FROM jobs ${tail(id)}`);
  await query({ text: statement(id), values: [] });
  const plan = sql`SET LOCAL statement_timeout = 0;`;
  plan.append(`EXPLAIN ANALYZE DELETE FROM jobs WHERE active`);
  log({ plan });
  await query(plan);
}

export async function writtenInFull(id: string, archive: boolean, next: string) {
  const client = await getClient();
  const request = { text: `INSERT INTO jobs (id) VALUES ($1)`, values: [] as string[] };
  request.values = [id];
  await client.query(request);
  await query(archive ? { text: "UPDATE jobs SET state = 'old'" } : { text: "DELETE FROM jobs" });
  await client.query({
    text: `INSERT INTO jobs (id, payload)
      VALUES ($1, jsonb_build_object('account_id', $2))`,
    values: [id, next],
  });
  await query({ text: "UPDATE jobs SET payload = jsonb_build_object('owner_id', $1)", values: [id] });
  await query(archive ? { text: "DELETE FROM jobs" } : { text: `UPDATE jobs SET payload = '{"team_id": 1}'::jsonb` });
  const replaced = { text: "INSERT INTO jobs (id) VALUES ($1)", values: [id] };
  replaced.text = next;
  await query(replaced);
  const assigned = { text: "INSERT INTO jobs (id) VALUES ($1)", values: [id] };
  Object.assign(assigned, { text: next });
  await query(assigned);
  await query({ text: `INSERT INTO jobs (id) VALUES ${tail(id)}`, values: [] });
}

export async function otherName(id: string, next: string) {
  const client = await getClient();
  const request = { text: "INSERT INTO jobs (id) VALUES ($1)", values: [id] };
  const other = request;
  other.text = next;
  await client.query(request);
  await query("EXPLAIN ANALYZE " + statement(id));
}

const shared = { text: "UPDATE jobs SET state = 'old'" };

export async function sharedRequest() {
  await query(shared);
}

export function changeShared(next: string) {
  shared.text = next;
}
