import { Pool } from "pg";

const pool = new Pool();

export const run = async () => {
  const client = await pool.connect();
  await pool.query("select 1");
  client.release();
};

export default async () => {
  const client = await pool.connect();
  await pool.query("select 2");
  client.release();
};
