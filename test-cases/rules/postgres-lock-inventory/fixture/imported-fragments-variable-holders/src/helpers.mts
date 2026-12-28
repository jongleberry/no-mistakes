import type { SQLStatement } from "sql-template-strings";
import { sql } from "@example/db";
export function filtered({ filter }: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}
export function nestedFiltered(options: { inner: { filter: SQLStatement } }) {
  return sql`SELECT id FROM members WHERE ${options.inner.filter}`;
}
export function memberFiltered(options: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${options.filter}`;
}
export function anyOf(parts: SQLStatement[]) {
  const result = sql`SELECT id FROM members WHERE active = `;
  for (const part of parts) {
    result.append(part);
  }
  return result;
}
export class ImportedBox {
  constructor(value: { filter: unknown }) {
    void value;
  }
}
export function pass(strings: TemplateStringsArray, ...values: unknown[]) {
  void values;
  return strings[0];
}
export function filteredIgnoring({ filter }: { filter: SQLStatement }, _ignored = false) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}
