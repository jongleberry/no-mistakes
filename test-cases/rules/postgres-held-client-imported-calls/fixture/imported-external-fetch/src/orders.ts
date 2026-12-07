import { pool } from "./db";
import { notify } from "./notify";
import { withTransaction } from "./tx";

export async function publishInTx(id: string) {
  return withTransaction(pool, async (tx) => {
    await tx.query("select id from orders where id = $1", [id]);
    await notify(id);
  });
}

export async function publishInConnect(id: string) {
  const client = await pool.connect();
  try {
    await client.query("select id from orders where id = $1", [id]);
    await notify(id);
  } finally {
    client.release();
  }
}
