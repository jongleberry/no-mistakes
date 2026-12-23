import { sql } from "@example/db";

export function insertInto(table: string) {
  const query = sql`INSERT INTO ${sql.raw(table)} (a) VALUES `;
  query.append(sql`(${1})`);
  return query;
}

export function selectFrom(table: string) {
  const query = sql`SELECT id FROM ${sql.raw(table)} WHERE `;
  query.append(sql`id = ${1}`);
  return query;
}

export function grant() {
  const query = sql`GRANT SELECT ON items TO `;
  query.append(sql`reader`);
  return query;
}

export function filtered() {
  const query = sql`SELECT * FROM items WHERE `;
  query.append(sql`tags.id = items.tag_id`);
  return query;
}

export function whole(table: string) {
  const query = sql`SELECT id FROM ${sql.raw(table)}`;
  query.append(sql` WHERE id = ${1}`);
  return query;
}

export function insertPlain(table: string) {
  const query = sql`INSERT INTO ${table} (a) VALUES `;
  query.append(sql`(${1})`);
  return query;
}

export function selectPlain(config: Config) {
  const query = sql`SELECT id FROM ${config.table} WHERE `;
  query.append(sql`id = ${1}`);
  return query;
}

export function appendedName(table: string) {
  const query = sql`SELECT id FROM `;
  query.append(sql`${table} WHERE id = ${1}`);
  return query;
}
