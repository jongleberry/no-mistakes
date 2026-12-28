import { query, sql } from "@example/db";
import { addConditions } from "./filters";

export async function run(flag: boolean, id: string) {
  const where = flag ? sql`active = true` : id;
  addConditions(where);
  await query(sql`SELECT id FROM items WHERE ${where}`);

  const control = sql`active = true`;
  addConditions(control);
  await query(sql`SELECT id FROM items WHERE ${control}`);
}

export async function bindOnly(flag: boolean, id: string) {
  const value = flag ? id : "other";
  addConditions(value);
  await query(sql`SELECT id FROM items WHERE id = ${value}`);
}
