import sql from "sql-template-strings";

export function getSession() {
  return { roles: ["admin"] };
}

export function buildQuery(admin: boolean) {
  return sql`SELECT * FROM bins`.append(admin ? sql` FOR UPDATE` : sql``);
}
