import { Pool } from "pg";

const p1 = new Pool({ host: "primary.example.invalid" });
const p2 = new Pool({ host: "replica.example.invalid" });

export async function loadOrder() {
  let c1;
  let c2;
  try {
    try {
      c1 = await p1.connect();
      await c1.query("select 1");
      c1.release();
      c2 = await p2.connect();
    } finally {
      // no-op finalizer
    }
  } catch {
    await p2.query("select 1");
  } finally {
    c2?.release();
  }
}

export async function releaseAliasOnNormalPath() {
  const client = await p1.connect();
  let alias;
  try {
    await client.query("select 1");
    alias = client;
  } finally {
    alias?.release();
  }
  return p1.query("select 1");
}
