import { query } from "@example/db";

export async function listPosts(status: string, filter: string) {
  await query(`SELECT id FROM posts WHERE status = ${status} ${filter}`);
}

export async function brokenQuery() {
  await query("SELECT FROM");
}
