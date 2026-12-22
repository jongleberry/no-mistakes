import * as db from "@example/db";
import { beginTransaction, type QueryExecutor } from "@example/db";
import { repo } from "@example/store";

async function forward(id: string, tx: QueryExecutor) {
  await db.query("SELECT id FROM accounts WHERE id = $1", [id], tx);
  await db.query("SELECT id FROM accounts WHERE id = $1", [id], { query: tx });
}

async function save(id: string, tx: QueryExecutor) {
  await repo.save(id, { query: tx });
}

export async function run(id: string) {
  await using tx = await beginTransaction();
  await db.query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE", [id], { query: tx });
  await db.query("SELECT id FROM accounts WHERE id = $1", [id], tx);
  await forward(id, tx);
  await repo.save(id, tx);
  await repo.save(id, { query: tx });
  await save(id, tx);
}
