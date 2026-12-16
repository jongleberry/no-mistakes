import { pool } from "./db";

export async function declared(validate, replacement) {
  let client = await pool.connect();
  let [saved, ignored = (saved = replacement)] =
    (validate(), [client, void (client = replacement)]);
  saved.release();
  await pool.query("declared default");
}

export async function assigned(replacement) {
  let client = await pool.connect();
  let saved, ignored;
  const value = ([saved, ignored = (saved = replacement)] =
    [client, void (client = replacement)], saved.release());
  await pool.query("assigned default");
}

export async function skipped(validate, replacement) {
  let client = await pool.connect();
  let [saved, ignored = (saved = replacement)] =
    (validate(), [client, 1, (client = replacement)]);
  saved.release();
  await pool.query("skipped default");
}
