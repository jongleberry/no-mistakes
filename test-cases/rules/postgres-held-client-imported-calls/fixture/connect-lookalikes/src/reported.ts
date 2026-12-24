import type { Pool } from "pg";

export async function pool(target: Pool, url: string) {
  const connection = await target.connect();
  try {
    await fetch(url);
  } finally {
    connection.release();
  }
}
