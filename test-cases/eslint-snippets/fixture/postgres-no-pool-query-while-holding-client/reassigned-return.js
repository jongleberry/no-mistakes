import { Pool } from "pg";

const poolA = new Pool({ host: "a.example.invalid" });
const poolB = new Pool({ host: "b.example.invalid" });

function choose(p) {
  p = poolB;
  return p;
}

export async function loadOrder() {
  const client = await choose(poolA).connect();
  try {
    return await poolB.query("select 1");
  } finally {
    client.release();
  }
}
