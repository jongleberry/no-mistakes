import { poolA, poolB } from "./db";
import { loadLines } from "./order-lines";

export async function loadSameFactoryPool(id: string) {
  const client = await poolA.connect();
  try {
    await client.query("select id from orders where id = $1", [id]);
    return await loadLines(poolA, id);
  } finally {
    client.release();
  }
}

export async function loadOtherFactoryPool(id: string) {
  const client = await poolA.connect();
  try {
    await client.query("select id from orders where id = $1", [id]);
    return await loadLines(poolB, id);
  } finally {
    client.release();
  }
}
