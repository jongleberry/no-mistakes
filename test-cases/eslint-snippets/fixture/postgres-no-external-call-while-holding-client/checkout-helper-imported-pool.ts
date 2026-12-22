import { pool } from "./db";
import { borrowClient } from "./checkout";

export async function checkoutImportedPool(url: string) {
  const client = await borrowClient(pool);
  await fetch(url);
  client.release();
}
