import type { Pool } from "pg";

export async function first(pool: Pool) {
  /* no-mistakes-disable-next-line postgres-no-offset: small table */
  await pool.query(
    `SELECT id FROM users
     ORDER BY id LIMIT 5 OFFSET 5`,
  );
}

export const second = (pool: Pool) => (
  <ul>
    {/* no-mistakes-disable-next-line postgres-no-offset: small table */}
    {pool.query(
      `SELECT id FROM teams
       ORDER BY id LIMIT 5 OFFSET 5`,
    )}
  </ul>
);

export async function third(pool: Pool) {
  /* no-mistakes-disable-next-line postgres-bounded-statements: another rule */
  await pool.query(
    `SELECT id FROM roles
     ORDER BY id LIMIT 5 OFFSET 5`,
  );
}

export async function fourth(pool: Pool) {
  /* no-mistakes-disable-next-line postgres-no-offset: code follows */ const db = pool;
  await db.query(
    `SELECT id FROM badges
     ORDER BY id LIMIT 5 OFFSET 5`,
  );
}
