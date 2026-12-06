import { Pool } from "pg";

const primary = new Pool({ host: "primary.example.invalid" });
const replica = new Pool({ host: "replica.example.invalid" });

export async function loadOrder(usePrimary) {
  let client;
  if (usePrimary) client = await primary.connect();
  try {
    client ??= client = await replica.connect();
    await replica.query("select 1");
  } finally {
    client?.release();
  }
}
