import { read, write, sql, type QueryOptions } from "@example/db";

type Row = { id: string };

export async function addRow(id: string, options?: QueryOptions) {
  const { rows: [row] } = await write<Row>(sql`INSERT INTO tasks (id) VALUES (${id}) RETURNING id`, options);
  return row;
}

export async function getRow(id: string, options?: QueryOptions) {
  return read<Row>(sql`SELECT id FROM tasks WHERE id = ${id}`, options);
}

export function load(id: string, options: QueryOptions = {}) {
  return getRow(id, options);
}

export function lookup(id: string, options?: QueryOptions) {
  const execute = (query) => query(sql`SELECT id FROM tasks WHERE id = ${id}`);
  return execute(options?.query ?? read);
}

export function reserve(id: string, options?: QueryOptions) {
  const execute = (query) => query(sql`SELECT id FROM tasks WHERE id = ${id} FOR UPDATE`);
  return execute(options?.query ?? read);
}

export function addBatch(fragment: string, options?: QueryOptions) {
  const insert = sql`INSERT INTO tasks (id) VALUES `;
  insert.append(fragment);
  return write(insert, options);
}

export function reserveDirect(id: string, options?: QueryOptions) {
  return read<Row>(sql`SELECT id FROM tasks WHERE id = ${id} FOR SHARE`, options);
}

export function unproven(options: QueryOptions, read: Function) {
  const execute = (query) => query(sql`SELECT id FROM tasks`);
  return execute(options?.query ?? read);
}
