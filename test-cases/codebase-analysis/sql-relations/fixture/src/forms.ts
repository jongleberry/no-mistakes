import { sql } from "@example/db";

export const parenthesizedTag = (sql)`SELECT 1 FROM parenthesized_tag`;
export const satisfied = (sql satisfies Tag)`SELECT 1 FROM satisfies_tag`;
export const either = (maybe || sql)`SELECT 1 FROM logical_tag`;
export const assignedTag = (slot = sql)`SELECT 1 FROM assignment_tag`;
export const awaitedTag = async () => (await load())`SELECT 1 FROM awaited_tag`;
export const parameterMember = (db: Db) => db.sql`SELECT 1 FROM parameter_member`;
export const globalMember = globalThis.sql`SELECT 1 FROM global_member`;
export const invoked = (() => sql)()`SELECT 1 FROM invoked_tag`;
export const twice = createTwice()()`SELECT 1 FROM twice_called`;
export const bound = sql.bind(null)`SELECT 1 FROM bound_tag`;
export function loops(tags: Tag[]) {
  for (const each of tags) each`SELECT 1 FROM loop_binding`;
  const [first] = [sql];
  first`SELECT 1 FROM array_pattern`;
  const { ...rest } = holderOf(sql);
  rest.sql`SELECT 1 FROM rest_member`;
  try {
    run();
  } catch (caught) {
    caught`SELECT 1 FROM catch_binding`;
  }
}

export function receivers(extra: string, parts: string[], map: Map<string, Query>) {
  const q = sql`SELECT * FROM items`;
  q[`append`](extra);
  q.append(...parts);
  map.get("k").append(extra);
  (q ?? fallback).append(extra);
  for (const each of queries) each.append(extra);
}
export function defaulted(query = sql`SELECT * FROM items`) {
  query.append(" JOIN defaulted ON true");
}
export function arrayPattern() {
  const [query] = [sql`SELECT * FROM items`];
  query.append(" JOIN array_receiver ON true");
}

export const aliasHole = (on: boolean) => {
  const filter = sql`WHERE a = 1`;
  const same = filter;
  return sql`SELECT * FROM items ${same}`;
};
export const eitherHole = (more: Fragment) => sql`SELECT * FROM items ${more || sql``}`;
export const callHole = () => sql`SELECT * FROM items ${where()}`;
export const stringHole = sql`SELECT * FROM items ${"WHERE a = 1"}`;
export const commented = (more: Fragment) => sql`SELECT * FROM items -- ${more}
`;
export const blockCommented = (more: Fragment) => sql`SELECT * FROM items /* ${more} */`;
export const twoHoles = (a: Fragment, b: Fragment) => sql`SELECT * FROM items ${a} ${b}`;
export const afterAlias = (more: Fragment) => sql`SELECT * FROM items i ${more}`;
export const afterString = (more: Fragment) => sql`SELECT * FROM items WHERE a = 'x' ${more}`;
export const afterNumber = (more: Fragment) => sql`SELECT * FROM items WHERE a = 1 ${more}`;
export const afterParen = (more: Fragment) => sql`SELECT count(*) ${more}`;
export const sortWord = (dir: Fragment) => sql`SELECT * FROM items ORDER BY a ${dir}`;
export const sortList = (a: Fragment, b: Fragment) => sql`SELECT * FROM items ORDER BY ${a}, ${b}`;
export const conditionHole = (c: Fragment) => sql`SELECT CASE WHEN ${c} THEN 1 END FROM items`;
export const listItem = (c: Fragment) => sql`SELECT ${c}, id FROM items`;
export const inParens = (ids: Fragment) => sql`SELECT * FROM items WHERE id IN (${ids})`;
export const inFrom = (sub: Fragment) => sql`SELECT * FROM (${sub}) AS s`;
export const exists = (sub: Fragment) => sql`SELECT * FROM items WHERE EXISTS (${sub})`;
export const cte = (sub: Fragment) => sql`WITH a AS (${sub}) SELECT * FROM a`;
export const castType = (type: Fragment) => sql`SELECT id::${type} FROM items`;
export const operator = (op: Fragment) => sql`SELECT * FROM items WHERE a ${op} 1`;
export const whole = (statement: Fragment) => sql`${statement}`;
