import { beginTransaction, write, onCommit as schedule, withOptions, type Options } from "@example/db";
import sql from "sql-template-strings";
import { READ } from "./queries";
import { getStatement } from "@example/store";

const FIELDS = "id, status";

async function update(run, id: number) {
  await run(sql`UPDATE tasks SET status = 'done' WHERE id = ${id}`);
  const statement = sql`SELECT id FROM tasks WHERE id = ${id}`;
  await run(statement);
  await run(`SELECT ${FIELDS} FROM tasks WHERE id = $1`, [id]);
  const batch = sql`SELECT id FROM tasks`;
  batch.append(sql` WHERE id = ${id}`);
  await run(batch);
  await run(READ);
}

async function finish(tx, ok: boolean) {
  schedule(tx, () => console.log("done"));
  if (ok) await tx.commit();
  else await tx.rollback();
  tx.release();
}

async function reserve(options: Options) {
  if (!options.query || !("query" in options)) return;
  const run = options.query ?? write;
  await run(sql`SELECT id FROM tasks WHERE id = ${options.id} FOR UPDATE`);
}

async function pass(options: Options) {
  await reserve({ ...options, extra: 1 });
}

async function wrap(query) {
  const options = { query };
  await pass(options);
}

async function viaCallback(options: Options) {
  return withOptions(options, async run => {
    await run("SELECT id FROM tasks FOR SHARE");
  });
}

async function opaque(query, adapter: { lock(run: unknown): Promise<void> }) {
  await adapter.lock(query);
  await query(getStatement());
}

export async function process(id: number, adapter: { lock(run: unknown): Promise<void> }) {
  await using query = await beginTransaction();
  await query(sql`UPDATE tasks SET status = 'done' WHERE id = ${id}`);
  const statement = sql`SELECT id FROM tasks WHERE id = ${id}`;
  await query(statement);
  await query(`SELECT ${FIELDS} FROM tasks WHERE id = $1`, [id]);
  const batch = sql`SELECT id FROM tasks`;
  batch.append(sql` WHERE id = ${id}`);
  await query(batch);
  await query(READ);
  await update(query, id);
  await wrap(query);
  await viaCallback({ query });
  await opaque(query, adapter);
  schedule(query, () => console.log("done"));
  await finish(query, true);
}

async function retry(execute, id: number) {
  const lookup = sql`SELECT id FROM tasks WHERE id = ${id}`;
  const first = await execute(lookup);
  return first.rows.length ? first : execute(lookup);
}

async function store({ query, meta: { id }, ...fields }) {
  await query(sql`UPDATE tasks SET status = ${fields.status} WHERE id = ${id}`);
  await reserve({ query, id });
}

async function forward({ id, ...options }: Options) {
  return reserve({ ...options, id });
}

export async function batch(id: number) {
  await using query = await beginTransaction();
  await retry(query, id);
  await store({ query, meta: { id }, status: "done" });
  await forward({ query, id });
}

async function lazy(query) {
  const { lease: lock } = await import("./queries");
  await lock({ query });
}

async function changed(query) {
  const select = sql`SELECT id FROM tasks`;
  await query(select);
  select.append(getStatement());
  await query(select);
}

export async function dispatch() {
  await using query = await beginTransaction();
  await lazy(query);
  await changed(query);
  const { lease } = await import("./queries");
  await lease({ query });
}
