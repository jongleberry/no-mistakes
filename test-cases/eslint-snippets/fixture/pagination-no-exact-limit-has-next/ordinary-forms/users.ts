import { listUsers, pool } from "./db";

export async function destructured(limit: number) {
  const { rows } = await pool.query("select * from users limit $1", [limit]);
  return { rows, hasNext: rows.length === limit }; // report
}

export async function renamed(limit: number) {
  const { rows: users } = await listUsers({ limit });
  return { users, hasNext: users.length >= limit }; // report
}

export async function twoSteps(limit: number) {
  const result = await pool.query("select * from users limit $1", [limit]);
  const { rows } = result;
  return { rows, hasNext: rows.length === limit }; // report
}

export async function member(limit: number) {
  const result = await pool.query("select * from users limit $1", [limit]);
  return { rows: result.rows, hasNext: result.rows.length === limit }; // report
}

export async function extraRow(limit: number) {
  const { rows } = await listUsers({ limit: limit + 1 });
  return { rows: rows.slice(0, limit), hasNext: rows.length > limit };
}

export async function otherProperty(limit: number) {
  const { warnings } = await listUsers({ limit });
  return { hasNext: warnings.length === limit };
}

export async function computed(limit: number, rows: "rows") {
  const { [rows]: users } = await listUsers({ limit });
  return { hasNext: users.length === limit };
}

export async function nested(limit: number) {
  const {
    page: { rows },
  } = await listUsers({ limit });
  return { hasNext: rows.length === limit };
}

export async function withDefault(limit: number) {
  const { rows = [] } = await listUsers({ limit });
  return { hasNext: rows.length === limit };
}

export async function replaced(limit: number) {
  let { rows } = await listUsers({ limit });
  rows = rows.filter((row) => row.active);
  return { hasNext: rows.length === limit };
}

export function argument({ rows }: { rows: string[] }, limit: number) {
  return { hasNext: rows.length === limit };
}

export function eachPage(pages: { rows: string[] }[], limit: number) {
  const full = [];
  for (const { rows } of pages) {
    const hasMore = rows.length === limit;
    full.push(hasMore);
  }
  return full;
}

export async function eachStreamedPage(pages: AsyncIterable<{ rows: string[] }>, limit: number) {
  const full = [];
  for await (const { rows } of pages) {
    const hasMore = rows.length === limit;
    full.push(hasMore);
  }
  return full;
}

export async function overwritten(limit: number, cached: string[]) {
  const result = await listUsers({ limit });
  result.rows = cached;
  const { rows } = result;
  return { hasNext: rows.length === limit };
}

export async function filtered(limit: number) {
  const result = await listUsers({ limit });
  result.rows = result.rows.filter((row) => row.active);
  const { rows } = result;
  return { hasNext: rows.length === limit };
}

export async function otherWrite(limit: number) {
  const result = await listUsers({ limit });
  result.warnings = [];
  const { rows } = result;
  result.rows = [];
  return { hasNext: rows.length === limit }; // report
}
