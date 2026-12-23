import { sql } from "@example/db";

const known = sql`SELECT * FROM items`;

export const orderBy = (q: Fragment) => sql`${q} ORDER BY created_at`;
export const limit = (q: Fragment) => sql`${q} LIMIT 10`;
export const offset = (q: Fragment) => sql`${q} OFFSET 10`;
export const where = (q: Fragment) => sql`${q} WHERE id = 1`;
export const groupBy = (q: Fragment) => sql`${q} GROUP BY id`;
export const having = (q: Fragment) => sql`${q} HAVING count(*) > 1`;
export const and = (q: Fragment) => sql`${q} AND hidden = false`;
export const or = (q: Fragment) => sql`${q} OR hidden = false`;
export const union = (q: Fragment) => sql`${q} UNION SELECT id FROM tags`;
export const intersect = (q: Fragment) => sql`${q} INTERSECT SELECT id FROM tags`;
export const except = (q: Fragment) => sql`${q} EXCEPT SELECT id FROM tags`;
export const returning = (q: Fragment) => sql`${q} RETURNING id`;
export const forUpdate = (q: Fragment) => sql`${q} FOR UPDATE`;
export const join = (q: Fragment) => sql`${q} JOIN tags ON true`;
export const leftJoin = (q: Fragment) => sql`${q} LEFT JOIN tags ON true`;
export const from = (q: Fragment) => sql`${q} FROM tags`;
export const parenthesized = (q: Fragment) => sql`(${q} ORDER BY id LIMIT 1) UNION SELECT id FROM tags`;
export const secondOperand = (q: Fragment) => sql`SELECT id FROM tags UNION ${q} ORDER BY id`;
export const semicolon = (q: Fragment) => sql`SELECT 1; ${q} ORDER BY id`;

export const star = (rest: Fragment) => sql`SELECT * ${rest}`;
export const qualifiedStar = (rest: Fragment) => sql`SELECT i.* ${rest}`;
export const bracket = (rest: Fragment) => sql`SELECT tags[1] ${rest}`;
export const dollar = (rest: Fragment) => sql`SELECT $$a$$ ${rest}`;

export const castValue = sql`${1}::uuid`;
export const knownLeading = sql`${known} ORDER BY id`;
export const product = (price: number) => sql`SELECT total * ${price} FROM items`;
export const listed = (a: string) => sql`${a}, name`;
