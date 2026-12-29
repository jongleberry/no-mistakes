import { createPool } from "./pools.mjs";

const pool = createPool();
const client = await pool.connect();
await pool.query("select 1");
client.release();
