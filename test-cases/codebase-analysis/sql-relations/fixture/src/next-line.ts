import { sql } from "@example/db";

export function grant() {
  const q =
    sql`GRANT SELECT ON`;
  q.append(" items TO bob");
  return q;
}

export function interpolatedName(table: string) {
  const q =
    sql`SELECT id FROM ${table} WHERE `;
  q.append(sql`id = ${1}`);
  return q;
}

export function condition() {
  const q =
    sql`SELECT * FROM items WHERE `;
  q.append(sql`items.id = ${1}`);
  return q;
}
