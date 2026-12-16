import { pool } from "./db";

export async function captured(validate, replacement) {
  let client = await pool.connect();
  const [alias] = (validate(), [client, (client = replacement)] as const);
  alias.release();
  await pool.query("captured");
}

export async function restored(replacement) {
  let client = await pool.connect();
  let alias;
  const value = ([alias] = [client, (alias = replacement)], alias.release());
  await pool.query("restored");
}

export async function replaced(validate, replacement) {
  let client = await pool.connect();
  const [, alias] = (validate(), [(client = replacement), client] as const);
  alias.release();
  await pool.query("replaced");
}

export async function assignedReplacement(replacement) {
  let client = await pool.connect();
  let alias;
  const value = ([, alias] = [(client = replacement), client], alias.release());
  await pool.query("assigned replacement");
}

export async function nestedReplacement(validate, replacement) {
  let client = await pool.connect();
  const [, [alias]] = (validate(), [(client = replacement), [client]]);
  alias.release();
  await pool.query("nested replacement");
}

export async function detachedName(validate, replacement) {
  let client = await pool.connect();
  const [alias] = (validate(), [client, (client = replacement)]);
  client.release();
  await pool.query("detached name");
}
