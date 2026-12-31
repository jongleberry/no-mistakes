import { numeric, alphabetic } from "./validators.mts";
import sql from "sql-template-strings";

export function lookup(key: string, access?: { tags: string[] }) {
  const match = numeric(key)
    ? sql`code = ${key}`
    : alphabetic(key)
      ? sql`label = ${key}`
      : sql`FALSE`;
  return sql`SELECT code FROM bins WHERE `
    .append(match)
    .append(sql` AND (active OR ${Boolean(access?.tags.includes("audit"))})`);
}

export function allowed(flag: boolean) {
  const clause = sql`(active`;
  if (!flag) clause.append(sql` AND available`);
  return clause.append(sql`)`);
}

export function reservation(key: string) {
  const suffix = numeric(key) ? sql`` : sql` FOR UPDATE`;
  return sql`SELECT * FROM bins`.append(suffix);
}

const amount = `sum(units)`;
export const totals = `${amount} AS quantity, ${amount} > 0 AS stocked`;

export function accessFilter(options: { trusted: boolean }) {
  return options.trusted ? sql`active` : sql`available`;
}
