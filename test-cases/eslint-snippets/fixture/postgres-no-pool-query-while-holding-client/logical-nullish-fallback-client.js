import { Pool } from "pg";

const primary = new Pool({ host: "primary.example.invalid" });
const replica = new Pool({ host: "replica.example.invalid" });

export async function loadOrder(usePrimary) {
  let client;
  if (usePrimary) client = await primary.connect();
  client ??= await replica.connect();
  client.release();
  return primary.query("select 1");
}
