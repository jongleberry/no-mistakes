import { query } from "@x/db";
export async function list() {
  await query("/* list */ SELECT id FROM posts WHERE id = $1");
}
