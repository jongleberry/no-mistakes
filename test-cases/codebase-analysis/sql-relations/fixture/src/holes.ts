import { sql } from "@example/db";

const tags = sql`JOIN tags t ON t.item_id = items.id`;
const filter = sql`WHERE items.hidden = false`;

export const known = sql`SELECT * FROM items ${tags} ${filter}`;
export const choice = (on: boolean) => sql`SELECT * FROM items ${on ? filter : sql``}`;
export const guarded = (on: boolean) => sql`SELECT * FROM items ${on && filter}`;
export const passedIn = (join: Fragment) => sql`SELECT * FROM items ${join}`;
export const afterWhere = (more: Fragment) => sql`SELECT * FROM items WHERE a = 1 ${more}`;
export const inValue = (id: string) => sql`SELECT * FROM items WHERE id = ${id}`;
export const table = (name: Fragment) => sql`SELECT * FROM ${name}`;
export const schema = (name: Fragment) => sql`SELECT * FROM ${name}.items`;
export const suffix = (name: string) => sql`SELECT * FROM items_${name}`;
export const updated = (name: Fragment) => sql`UPDATE ${name} SET a = 1`;
export const clauseFirst = (head: Fragment) => sql`${head} SELECT * FROM items`;
export const multiline = (id: string) => sql`
  SELECT *
  FROM items
  WHERE id = ${id.trim(
  )}
  AND owner IN (SELECT id FROM owners)
`;

export function zoned(tz: string) {
  return sql`SELECT id FROM items WHERE created_at < now() AT TIME ZONE ${tz}`;
}

export function zonedColumn(tz: string) {
  return sql`SELECT created_at at time zone ${tz} FROM tags`;
}

export function zoneType(constraint: string) {
  return sql`ALTER TABLE accounts ADD COLUMN seen timestamp with time zone ${constraint}`;
}
