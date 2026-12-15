import { pool } from "./db";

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
