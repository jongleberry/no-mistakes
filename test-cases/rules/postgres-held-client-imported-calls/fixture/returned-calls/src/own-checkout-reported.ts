import { pool } from "./db";
import { parse } from "./notify";

export async function awaitedChain(url: string) {
  const client = await pool.connect();
  try {
    await fetch(url).then(parse);
  } finally {
    client.release();
  }
}

export async function releasedByContinuation(url: string) {
  const client = await pool.connect();
  return fetch(url).finally(() => client.release());
}
