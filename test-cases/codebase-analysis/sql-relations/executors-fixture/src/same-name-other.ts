import { query as otherQuery, read } from "@example/other";
import { query } from "@example/db";

declare function html(strings: TemplateStringsArray): string;

export async function runCleanTwins(dynamicSql: string) {
  await otherQuery("SELECT id FROM ghost_other");
  await otherQuery(dynamicSql);
  await read("SELECT id FROM ghost_read");
  const write = (text: string) => text;
  write("DELETE FROM ghost_local");
  const text = html`SELECT id FROM ghost_tag`;
  return text;
}

export function shadowed(query: (text: string) => void) {
  query("SELECT id FROM ghost_shadow");
}

export function usesImportedQuery() {
  return query("SELECT id FROM real_items");
}
