import { beginTransaction } from "@example/db";
import { archiveItem } from "../lib/items";

export async function queryBefore(id: string) {
  await using tx = await beginTransaction();
  await tx.query("SELECT 1");
  await archiveItem(id, tx);
}

export async function queryAfter(id: string) {
  await using tx = await beginTransaction();
  await archiveItem(id, tx);
  await tx.query("SELECT 1");
}

export async function lockAfter(id: string) {
  await using tx = await beginTransaction();
  await archiveItem(id, tx);
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
}
