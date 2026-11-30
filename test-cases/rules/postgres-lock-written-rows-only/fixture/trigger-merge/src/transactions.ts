import { beginTransaction } from "@example/db";

export async function createOrder(id: string, selected: string) {
  const tx = await beginTransaction();
  await tx.query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE", [id]);
  await tx.query("SELECT id FROM incoming_accounts WHERE id = $1 FOR UPDATE", [id]);
  await tx.query("INSERT INTO orders (id, selected) VALUES ($1, $2)", [id, selected]);
}
