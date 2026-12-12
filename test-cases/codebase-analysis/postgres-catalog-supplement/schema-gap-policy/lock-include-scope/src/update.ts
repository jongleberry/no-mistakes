import { query } from "@example/db";

export async function rewrite() {
  await query("UPDATE accounts SET email = 'x' WHERE id = 1");
}
