import { sql } from "@example/db";

export function chained(mine: boolean) {
  let query = sql`SELECT * FROM items`;
  if (mine) {
    query = query.append(" JOIN owners ON owners.id = items.owner_id");
  }
  return query;
}

export function cycle() {
  const tail = tail as string;
  return sql`SELECT * FROM items`.append(tail);
}

export function sameLine() {
  const a = sql`SELECT * FROM items`, b = sql`DELETE FROM items`.append(" WHERE id = 1");
  return [a, b];
}

export function mutual() {
  const first = second as string;
  const second = first as string;
  return sql`SELECT * FROM items`.append(first);
}

export function wrapped() {
  const tail = " JOIN labels ON labels.item_id = items.id" as string;
  return sql`SELECT * FROM items`.append(tail);
}
