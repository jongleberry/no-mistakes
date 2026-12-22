import { beginTransaction, query as write, onCommit } from "@example/db";
import { Repo, statement } from "@example/storage";

async function unknown(tx, sql: string, flag: boolean) {
  await tx.execute(sql);
  const { execute } = tx;
  await execute(sql);
  await tx.raw`${sql}`;
  let run = tx.query;
  await run("SELECT id FROM tasks FOR UPDATE");
  const choose = flag ? tx.query : write;
  await choose("SELECT id FROM tasks FOR UPDATE");
  new Repo(tx);
}

async function controls(tx, flag: boolean) {
  await tx.commit();
  await tx.rollback();
  const { release } = tx;
  release();
  tx.close();
  await tx.query`SELECT id FROM tasks`;
  const run = tx.query;
  await run("SELECT id FROM tasks");
  const choose = flag ? write : runRead;
  await choose("SELECT id FROM tasks");
  new Repo(write);
  if (tx && typeof tx !== "undefined" && tx != null && "query" in tx) onCommit(tx);
  return tx;
}

function runRead(sql: string) {
  return write("SELECT id FROM tasks");
}

async function fallback(tx) {
  const run = tx.query || write;
  await run("SELECT id FROM tasks FOR UPDATE");
  const read = tx.query || write;
  await read("SELECT id FROM tasks");
}

async function reserve(options) {
  const label = options.label;
  await options.query("SELECT id FROM tasks WHERE id = $1 FOR UPDATE", [label]);
}

async function lookup(options) {
  if (!options.query) return;
  await options.query("SELECT id FROM tasks WHERE id = $1", [options.label]);
  return options;
}

async function forward(tx, label: string) {
  const options = { query: tx, label };
  await reserve(options);
  await lookup(options);
}

export async function process(flag: boolean) {
  await using tx = await beginTransaction();
  await unknown(tx, statement(flag), flag);
  await controls(tx, flag);
  await fallback(tx);
  await forward(tx, "open");
}

function checked(options, flag: boolean) {
  while (options?.query) break;
  do { break; } while (options?.query);
  if (options?.query || options?.client) onCommit({ ...options });
  if (options?.label !== "done") onCommit(flag ? { query: options.query } : {});
  return { options };
}

export async function inspect(flag: boolean) {
  await using tx = await beginTransaction();
  checked({ query: tx }, flag);
}
