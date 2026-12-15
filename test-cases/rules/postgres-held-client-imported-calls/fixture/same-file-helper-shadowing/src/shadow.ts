import { pool } from "./db";

export async function shadow(otherClient: any) {
  {
    const client = await pool.connect();
    async function finish(other: any) {
      {
        let client = other;
        client.release();
        await pool.query("select 1");
      }
    }
    await finish(otherClient);
    client.release();
  }
}
