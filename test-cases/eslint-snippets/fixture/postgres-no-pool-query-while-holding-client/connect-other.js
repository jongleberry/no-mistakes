import { Pool } from "pg";

const poolA = new Pool({ host: "a.example.invalid" });
const poolB = new Pool({ host: "b.example.invalid" });

export async function loadOrder() {
  const connect = poolB.connect;
  const client = await connect.call(poolB);
  try {
    return await poolA.query("select 1");
  } finally {
    client.release();
  }
}
