import { getClient, type DbClient } from "@example/db";
import { otherGetClient, type OtherClient } from "@example/other";

export async function runFactory() {
  const client = getClient();
  await client.query("SELECT id FROM items");
  const fake = otherGetClient();
  await fake.query("SELECT id FROM ghost_factory");
}

export async function runTyped(tx: DbClient) {
  return tx.query("INSERT INTO orders (id) VALUES ($1)", [1]);
}

export async function runFakeTyped(tx: OtherClient) {
  return tx.query("INSERT INTO ghost_type (id) VALUES ($1)", [1]);
}
