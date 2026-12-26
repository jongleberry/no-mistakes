import { query } from "@example/db";

export async function importedLockCallback(inner: any) {
  await inner("SELECT id FROM items FOR UPDATE");
}

export async function importedCleanCallback(inner: any) {
  await inner("SELECT id FROM items");
}

export async function importedLockDestructured({ query }: any) {
  await query("SELECT id FROM items FOR UPDATE");
}

export async function importedCleanDestructured({ query }: any) {
  await query("SELECT id FROM items");
}

export async function lockItem(id: string, options: any) {
  await query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id], options);
}

export async function archiveItem(id: string, options: any) {
  await query("UPDATE items SET archived = true WHERE id = $1", [id], options);
}

export async function lockByPos(id: string, run: any) {
  await run("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
}

export async function cleanByPos(id: string, run: any) {
  await run("SELECT id FROM items WHERE id = $1", [id]);
}
