import pg = require("pg");

const pool = new pg.Pool();

export async function runQuery() {
  const client = await pool.connect();
  await pool.query("select 1");
  client.release();
}
