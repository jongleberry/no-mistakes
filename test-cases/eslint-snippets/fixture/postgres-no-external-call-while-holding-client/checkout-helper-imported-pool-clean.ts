import { pool } from "./db";
import { borrowClient } from "./checkout";

export async function checkoutImportedPoolClean(url: string) {
  const client = await borrowClient(pool);
  await client.query("SELECT 1");
  client.release();
  await fetch(url);
}
