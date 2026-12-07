import { Pool } from "pg";

const poolA = new Pool({ host: "a.example.invalid" });
const poolB = new Pool({ host: "b.example.invalid" });

function load(p) {
  p = poolA;
  return p.query("select 1");
}

export async function loadOrder() {
  const client = await poolA.connect();
  try {
    return await load(poolB);
  } finally {
    client.release();
  }
}
