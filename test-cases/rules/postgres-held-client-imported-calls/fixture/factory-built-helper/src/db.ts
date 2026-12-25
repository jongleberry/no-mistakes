import { Pool } from "pg";

export const pool = new Pool();

export async function readUsers() {
  return pool.query("SELECT 1");
}
