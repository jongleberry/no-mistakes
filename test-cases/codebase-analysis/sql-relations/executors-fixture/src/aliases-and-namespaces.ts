import { query as runQuery } from "@example/db";
import * as db from "@example/db";
import * as otherDb from "@example/other";

export async function runAliasesAndNamespaces() {
  await runQuery("SELECT id FROM items");
  await db.query("SELECT id FROM orders");
  await otherDb.query("SELECT id FROM ghost_ns");
}
