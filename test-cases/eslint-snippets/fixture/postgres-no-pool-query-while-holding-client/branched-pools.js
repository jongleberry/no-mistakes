import { Pool } from "pg";

const poolA = new Pool({ host: "a.example.invalid" });
const poolB = new Pool({ host: "b.example.invalid" });

export async function loadOrder(flag) {
  let client;
  if (flag) client = await poolA.connect();
  else client = await poolB.connect();
  try {
    return await poolA.query("select 1");
  } finally {
    client.release();
  }
}
