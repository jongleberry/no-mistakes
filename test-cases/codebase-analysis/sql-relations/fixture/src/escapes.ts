import { sql } from "@example/db";

export const escaped = sql`SELECT *\nFROM items`;
export const escapedHole = (id: number) => sql`SELECT * FROM items\nWHERE id = ${id}\nAND EXISTS (SELECT 1 FROM tags)`;
export const unicode = sql`SELECT *\u000aFROM owners`;
export const mixed = sql`SELECT *\n
  FROM labels`;

export function appended() {
  const query = sql`SELECT * FROM items`;
  query.append("\n\nJOIN tags ON true");
  query.append("\n-- comment\n JOIN owners ON true");
  return query;
}
const tail = "\n JOIN labels ON true";
export function constant() {
  return sql`SELECT * FROM items`.append(tail);
}
