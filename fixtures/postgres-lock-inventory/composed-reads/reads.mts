import { numeric, alphabetic } from "./validators.mts";
import { read } from "@example/db";
import sql from "sql-template-strings";
import { lookup, allowed, totals, accessFilter } from "./filters.mts";

export function single(key: string) {
  return read(sql`/* single */ `.append(lookup(key)));
}

export async function search(key: string, opts = {}) {
  const exact = numeric(key);
  const named = alphabetic(key);
  if (!exact && !named) throw Error("bad key");
  const filter = exact ? "code = $1" : "upper(label) = upper($1)";
  const { rows } = await read<{ code: string }>(
    `SELECT code FROM bins WHERE ${filter} LIMIT 1`,
    [key],
    opts,
  );
  return rows;
}

export function batch(key: string, start: number | undefined, clerk?: { tags: string[] }) {
  const q = sql`WITH chosen AS (`.append(lookup(key)).append(sql`)
    SELECT * FROM stock WHERE code IN (SELECT code FROM chosen)`);
  if (start) q.append(sql` AND seq > ${start}`);
  q.append(sql` AND `).append(
    clerk ? accessFilter({ trusted: clerk.tags.includes("audit") }) : sql`publicly_listed`,
  );
  return read(q);
}

function page(start?: number, staff?: boolean) {
  const range = start ? sql` AND seq > ${start}` : sql``;
  const q = sql`WITH a AS (SELECT * FROM stock WHERE active`
    .append(range)
    .append(sql`), b AS (SELECT * FROM sales WHERE active`)
    .append(range)
    .append(sql`) SELECT `);
  q.append(totals)
    .append(sql` FROM a JOIN b USING (code) WHERE `)
    .append(allowed(staff));
  q.append(sql` LIMIT 10`);
  return { q, size: 10 };
}

export function list(start?: number, staff?: boolean) {
  const { q } = page(start, staff);
  return read(q);
}
