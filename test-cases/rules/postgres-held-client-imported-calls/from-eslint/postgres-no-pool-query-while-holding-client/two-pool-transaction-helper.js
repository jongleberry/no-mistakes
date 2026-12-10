import { Pool } from "pg";

const primary = new Pool({ host: "primary.example.invalid" });
const replica = new Pool({ host: "replica.example.invalid" });

function withTransaction(p, r, cb) {
  return p.connect().then((c) => cb(c, r));
}

export async function loadOrder() {
  const client = await primary.connect();
  try {
    return await withTransaction(primary, replica, async (tx, other) => other.query("select 1"));
  } finally {
    client.release();
  }
}
