import { listUsers, pool } from "./db";

export async function sizeInText() {
  const { rows } = await pool.query("SELECT id FROM users LIMIT 20");
  return { rows, hasNext: rows.length === 20 }; // report
}

export async function extraRow(limit: number) {
  const { rows } = await listUsers({ limit: limit + 1 });
  return { rows, hasNext: rows.length >= limit }; // report
}

export async function parameter(limit: number) {
  const { rows } = await pool.query("SELECT id FROM users LIMIT $1", [limit]);
  return { rows, hasNext: rows.length === limit }; // report
}

export async function strict(limit: number) {
  const { rows } = await listUsers({ limit: limit + 1 });
  return { rows: rows.slice(0, limit), hasNext: rows.length > limit };
}

export async function otherName() {
  const { rows } = await pool.query("SELECT id FROM users LIMIT 20");
  return { rows, hasMore: rows.length === 20 };
}

export async function member() {
  const result = await pool.query("SELECT id FROM users LIMIT 20");
  return { rows: result.rows, hasNext: result.rows.length === 20 };
}
