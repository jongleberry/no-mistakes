import { auditPool, pool } from "./db";

export async function repeatedTargetWrites(replacement) {
  let client;
  [client, client] = [await pool.connect(), replacement];
  client.release();
  await pool.query("select 'repeated-target-write'");
}

export async function rhsWriteInvalidatesAlias(replacement) {
  let client = await pool.connect();
  const [, alias] = [(client = replacement), client];
  alias.release();
  await pool.query("select 'rhs-write-alias'");
}

export async function defaultAfterRhsWrite(replacement) {
  let client = await pool.connect();
  const [alias = client] = [void 0, (client = replacement)];
  alias.release();
  await pool.query("select 'default-after-rhs-write'");
}

export async function capturedOldClient() {
  let client = await auditPool.connect();
  let alias;
  [client, alias] = [await pool.connect(), client];
  alias.release();
  await pool.query("select 'captured-old-client'");
  client.release();
}

export async function uncertainSkippedSlot() {
  let n = 0;
  const [,, client] = [(n = 1), n, await pool.connect()];
  await pool.query("select 'uncertain-skipped-slot'");
  client.release();
}

export async function earlierDefaultWrite(replacement) {
  let client = await pool.connect();
  const [unused = (client = replacement), alias = client] = [void 0, void 0];
  alias.release();
  await pool.query("select 'earlier-default-write'");
}

export async function explicitUndefinedDeclaration() {
  const client = await pool.connect();
  const [alias = client] = [void 0];
  alias.release();
  await pool.query("select 'explicit-undefined-declaration'");
}

export async function explicitUndefinedAssignment() {
  const client = await pool.connect();
  let alias;
  [alias = client] = [void 0];
  alias.release();
  await pool.query("select 'explicit-undefined-assignment'");
}
