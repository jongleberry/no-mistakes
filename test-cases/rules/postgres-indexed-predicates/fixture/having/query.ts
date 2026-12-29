import { query, sql } from "db";
export async function pebbles(value: number) {
  await query(sql`SELECT ridge FROM pebbles GROUP BY ridge HAVING ridge = ${value}`);
  await query(sql`SELECT shade FROM pebbles GROUP BY shade HAVING shade = ${value}`);
  await query(sql`SELECT shade FROM pebbles GROUP BY GROUPING SETS ((ridge, shade), (shade)) HAVING shade = ${value}`);
  await query(sql`SELECT shade FROM (SELECT shade, ridge FROM pebbles) p GROUP BY shade, ROLLUP(ridge) HAVING shade = ${value}`);
  await query(sql`WITH p AS (SELECT shade, ridge FROM pebbles) SELECT shade FROM p GROUP BY shade, CUBE(ridge) HAVING shade = ${value}`);
  await query(sql`SELECT shade FROM pebbles GROUP BY ROLLUP(shade) HAVING shade = ${value}`);
}
