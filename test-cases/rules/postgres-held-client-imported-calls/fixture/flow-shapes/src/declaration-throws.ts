import { pool } from "./db";

export async function completedDeclaratorWrite() {
  const client = await pool.connect();
  var alias = client;
  try {
    var alias = replacementClient(), unused = fail();
  } catch {
    alias.release();
    await pool.query("select 'completed-declarator-write'");
  }
  client.release();
}

export async function unmodifiedDeclaratorAlias() {
  const client = await pool.connect();
  var alias = client;
  try {
    var unused = fail();
  } catch {
    alias.release();
    await pool.query("select 'unmodified-declarator-alias'");
  }
  client.release();
}
