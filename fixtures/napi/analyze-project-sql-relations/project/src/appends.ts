import { sql } from "@example/db";

export function split() {
  const query = sql`SELECT * FROM `;
  query.append(sql`items`);
  return query;
}

export function removal() {
  const query = sql`DELETE FROM `;
  query.append(sql`items WHERE id = ${1}`);
  return query;
}

export function filtered(on: boolean) {
  const query = sql`SELECT * FROM items`;
  if (on) {
    query.append(sql` JOIN tags ON tags.item_id = items.id`);
  }
  query.append(" JOIN owners ON owners.id = items.owner_id");
  return query;
}

const tail = " JOIN labels ON labels.item_id = items.id";
export const fluent = sql`SELECT * FROM items`.append(tail).append(sql` FOR UPDATE`);

export function unread(extra: string) {
  return sql`SELECT * FROM items`.append(extra);
}

export const plain = "SELECT * FROM " + "plain_concat";
export const list: string[] = [];
list.push("x");

export function multiline() {
  const query = sql`
    SELECT *
    FROM items i
  `;
  query.append(sql`
    JOIN tags t ON t.item_id = i.id
  `);
  query.append(sql`
    JOIN owners o ON o.id = i.owner_id`);
  return query;
}

export function late() {
  const query = sql`SELECT * FROM
  `;
  query.append(sql`
    items`);
  return query;
}

export function versioned(id: string, version: number) {
  return sql`SELECT 1 FROM items item WHERE item.id = ${id} AND `
    .append(versionSql("item"))
    .append(sql` = ${version}`);
}
