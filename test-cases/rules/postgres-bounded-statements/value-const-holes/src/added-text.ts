import { query, sql } from "@example/db";

// Text added in a value position stays a bound value.
export async function bySlug() {
  return query(sql`SELECT id FROM widgets WHERE slug = ${"widget-" + "one"}`);
}

// In a name position it is part of the statement.
export async function ordered() {
  return query(sql`SELECT id FROM widgets w ORDER BY ${"w." + "name"}`);
}
