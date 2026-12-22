import { query } from "@example/db";

export async function runOtherShape() {
  await query("SELECT id FROM feeds UNION SELECT id FROM posts");
}
