import { query } from "@example/db";

export async function counted(id: string, name: string) {
  const values = [id];
  await query(`SELECT 1 FROM a WHERE x = $1 AND y = $${values.push(name)} AND z = $${values.length}::int`);
}

export async function optional(name?: string) {
  const filters = ["a"];
  if (name) filters.push("b", "c");
  await query(`SELECT 1 WHERE ${filters.join(" AND ")} LIMIT 1`);
}

export async function empty(name?: string) {
  const filters: string[] = [];
  if (name) filters.push("b");
  await query(`SELECT 1 WHERE ${filters.join(" OR ")}`);
}

export async function plus() {
  const names = ["a", "b"];
  await query("SELECT " + names.join(", "));
}

export async function whole() {
  const words = ["SELECT 1", "FROM a"];
  await query(words.join(" "));
}

export async function added(name?: string) {
  const filters: string[] = [];
  if (name) filters.push("b");
  const where = filters.length ? "WHERE (" + filters.join(" AND ") + ")" : "";
  await query(`SELECT 1 ${where} LIMIT 1`);
}
