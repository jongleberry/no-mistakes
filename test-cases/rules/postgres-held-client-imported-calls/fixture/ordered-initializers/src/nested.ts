import { pool } from "./db";

export async function declared(replacement) {
  let client = await pool.connect();
  const [,, [alias]] = [(client = replacement), client, [client]];
  alias.release();
  await pool.query("nested declaration");
}

export async function assigned(replacement) {
  let client = await pool.connect();
  let alias;
  [, [[alias]]] = [(client = replacement), [[client]]];
  alias.release();
  await pool.query("nested assignment");
}

export async function local(replacement) {
  let client = await pool.connect();
  const [[, alias]] = [[(client = replacement), client]];
  alias.release();
  await pool.query("local write");
}

export async function captured(replacement) {
  let client = await pool.connect();
  let other;
  const [, [alias]] = [(other = replacement), [client], (client = replacement)];
  alias.release();
  await pool.query("captured before write");
}
