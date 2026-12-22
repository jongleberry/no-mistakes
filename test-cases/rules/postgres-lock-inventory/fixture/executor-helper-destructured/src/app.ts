import { beginTransaction, type QueryExecutor } from "@example/db";

type Tx = { query: QueryExecutor; execute?: QueryExecutor };

async function innerLock(run: QueryExecutor) {
  const rows = await run("SELECT id FROM accounts WHERE id = $1 FOR UPDATE", [1]);
  return rows[0];
}

async function innerRead(run: QueryExecutor) {
  const rows = await run("SELECT id FROM accounts WHERE id = $1", [1]);
  return rows[0];
}

async function destructuredParamLock({ query }: Tx) {
  const rows = await query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE", [1]);
  return rows[0];
}

async function destructuredParamRead({ query }: Tx) {
  const rows = await query("SELECT id FROM accounts WHERE id = $1", [1]);
  return rows[0];
}

async function renamedParamLock({ query: run }: Tx) {
  const rows = await run("SELECT id FROM accounts WHERE id = $1 FOR UPDATE", [1]);
  return rows[0];
}

async function renamedParamRead({ query: run }: Tx) {
  const rows = await run("SELECT id FROM accounts WHERE id = $1", [1]);
  return rows[0];
}

async function destructuredBodyLock(executor: Tx) {
  const { query } = executor;
  const rows = await query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE", [1]);
  return rows[0];
}

async function destructuredBodyRead(executor: Tx) {
  const { query } = executor;
  const rows = await query("SELECT id FROM accounts WHERE id = $1", [1]);
  return rows[0];
}

async function executeMethodLock(executor: any) {
  return executor.execute("SELECT id FROM accounts WHERE id = $1 FOR UPDATE", [1]);
}

async function executeMethodRead(executor: any) {
  return executor.execute("SELECT id FROM accounts WHERE id = $1", [1]);
}

async function nestedPatternLock({ db: { query } }: any) {
  return query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE", [1]);
}

async function nestedPatternRead({ db: { query } }: any) {
  return query("SELECT id FROM accounts WHERE id = $1", [1]);
}

async function forwardDestructuredLock({ query }: Tx) {
  return innerLock(query);
}

async function forwardDestructuredRead({ query }: Tx) {
  return innerRead(query);
}

async function optionsMemberQueryLock(opts: { tx: Tx }) {
  const rows = await opts.tx.query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE", [1]);
  return rows[0];
}

async function boundQueryLock(executor: Tx) {
  const run = executor.query.bind(executor);
  const rows = await run("SELECT id FROM accounts WHERE id = $1 FOR UPDATE", [1]);
  return rows[0];
}

async function nestedMemberLock({ db: { client } }: any) {
  return client.query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE", [1]);
}

export async function run() {
  await using tx = await beginTransaction();
  await destructuredParamRead(tx);
  await renamedParamRead(tx);
  await destructuredBodyRead(tx);
  await forwardDestructuredRead(tx);
  await destructuredParamLock(tx);
  await renamedParamLock(tx);
  await destructuredBodyLock(tx);
  await forwardDestructuredLock(tx);
  await optionsMemberQueryLock({ tx });
  await boundQueryLock(tx);
  await executeMethodLock(tx);
  await executeMethodRead(tx);
  await nestedPatternLock(tx);
  await nestedPatternRead(tx);
  await nestedMemberLock(tx);
}
