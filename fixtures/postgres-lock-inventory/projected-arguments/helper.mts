import sql from "sql-template-strings";

export function remote(flag: boolean) {
  const q = sql`SELECT * FROM remote_bins`.append(flag ? sql` FOR UPDATE` : sql``);
  return { q };
}
