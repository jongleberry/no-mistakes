import { sql } from "@example/db";

const extra = sql`, tags t`;
export const joined = sql`SELECT * FROM items i ${extra}`;

export function conditional(on: boolean) {
  const q = sql`SELECT * FROM items i`;
  if (on) {
    q.append(sql`, labels l`);
  }
  return q;
}

export function plain() {
  return sql`SELECT * FROM items`.append(sql`, owners o`);
}

export const values = sql`, ${1}`;
export const sorted = sql`, created_at DESC`;
export const columns = sql`, id, title`;
