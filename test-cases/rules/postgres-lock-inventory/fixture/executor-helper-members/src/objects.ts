import { beginTransaction, type QueryExecutor } from "@example/db";
import { getClient, type Database } from "@example/store";

export class Accounts {
  constructor(private db: Database) {}

  async load(id: string) {
    await using tx = await beginTransaction();
    await this.db.query("SELECT id FROM accounts WHERE id = $1", [id], { query: tx });
    const client = this.db;
    await client.query("SELECT id FROM accounts WHERE id = $1", [id], tx);
  }
}

async function read(tx: QueryExecutor) {
  const client = getClient();
  await client.query("SELECT id FROM accounts", [], { query: tx });
}

export async function list() {
  await using tx = await beginTransaction();
  await read(tx);
}
