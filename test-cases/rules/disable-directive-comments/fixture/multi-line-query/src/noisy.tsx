import type { Pool } from "pg";
export const Note = () => <p>Don't</p>;
export async function page(pool: Pool) {
  await pool.query( // no-mistakes-disable-line postgres-no-offset: small table
    `SELECT id FROM users
     ORDER BY id LIMIT 5 OFFSET 5`,
  );
}
