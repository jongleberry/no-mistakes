import { Pool } from "pg";

const poolA = new Pool({ host: "a.example.invalid" });
const poolB = new Pool({ host: "b.example.invalid" });

export async function loadOrder() {
  let db = await poolA.connect();
  const c2 = await poolB.connect();
  const read = () => db.query("select 1");
  await read();
  db.release();
  db = poolB;
  try {
    return await read();
  } finally {
    c2.release();
  }
}
