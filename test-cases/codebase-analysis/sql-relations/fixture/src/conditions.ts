import { sql } from "@example/db";
import { visible } from "./filters";

const known = sql`EXISTS (SELECT 1 FROM tags t WHERE t.item_id = items.id)`;

export const afterWhere = (cond: Fragment) => sql`SELECT id FROM items WHERE ${cond}`;
export const imported = sql`SELECT id FROM items WHERE ${visible}`;
export const afterAnd = (cond: Fragment) => sql`SELECT id FROM items WHERE a = 1 AND ${cond}`;
export const beforeAnd = (cond: Fragment) => sql`SELECT id FROM items WHERE ${cond} AND a = 1`;
export const beforeOr = (cond: Fragment) => sql`SELECT id FROM items WHERE ${cond} OR a = 1`;
export const negated = (cond: Fragment) => sql`SELECT id FROM items WHERE NOT ${cond}`;
export const grouped = (cond: Fragment) => sql`SELECT id FROM items WHERE (a = 1 OR ${cond})`;
export const joined = (cond: Fragment) => sql`SELECT id FROM items JOIN tags ON ${cond}`;
export const having = (cond: Fragment) => sql`SELECT a FROM items GROUP BY a HAVING ${cond}`;
export const terminated = (cond: Fragment) => sql`SELECT id FROM items WHERE ${cond};`;
export const beforeOrder = (cond: Fragment) => sql`SELECT id FROM items WHERE ${cond} ORDER BY id`;
export const beforeGroup = (cond: Fragment) => sql`SELECT a FROM items WHERE ${cond} GROUP BY a`;
export const beforeLimit = (cond: Fragment) => sql`SELECT id FROM items WHERE ${cond} LIMIT 1`;
export const fragmentOnly = (cond: Fragment) => sql`WHERE ${cond}`;
export const columns = (list: Fragment) => sql`SELECT ${list} FROM items`;
export const sorted = (sort: Fragment) => sql`SELECT id FROM items ORDER BY ${sort}`;

export const leftValue = (id: string) => sql`SELECT * FROM items WHERE ${id} = items.id`;
export const rightValue = (id: string) => sql`SELECT * FROM items WHERE a = 1 AND items.id = ${id}`;
export const between = (a: string, b: string) => sql`SELECT * FROM items WHERE n BETWEEN ${a} AND ${b}`;
export const inList = (id: string) => sql`SELECT * FROM items WHERE ${id} IN (1, 2)`;
export const knownFragment = sql`SELECT id FROM items WHERE ${known}`;
export const limit = (n: number) => sql`SELECT id FROM items LIMIT ${n}`;
export const called = (id: string) => sql`SELECT lower(${id}) FROM items WHERE id = ANY(${[id]})`;
export const values = (a: string) => sql`INSERT INTO items (a) VALUES (${a})`;
export const assigned = (a: string) => sql`UPDATE items SET a = ${a} WHERE id = ${a}`;

export const groupUnion = (cols: Fragment) =>
  sql`SELECT a FROM items GROUP BY ${cols} UNION SELECT a FROM tags`;
export const groupIntersect = (cols: Fragment) =>
  sql`SELECT a FROM items GROUP BY ${cols} INTERSECT SELECT a FROM tags`;
export const orderExcept = (cols: Fragment) =>
  sql`SELECT a FROM items ORDER BY ${cols} EXCEPT SELECT a FROM tags`;
