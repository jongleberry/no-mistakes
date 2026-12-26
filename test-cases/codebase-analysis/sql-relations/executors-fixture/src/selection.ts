import { query, read, runCustom } from "@example/db";

export async function runSelection() {
  await query("SELECT id FROM items");
  await read("SELECT id FROM orders");
  await runCustom("SELECT id FROM events");
}
