import { query } from "@db/a";
import sql from "sql-template-strings";

export interface Reader {
  read(text: string): Promise<unknown>;
}

export function accounts() {
  return query("SELECT account_id FROM entries GROUP BY account_id");
}

// An unexecuted builder is a fragment, not a statement.
export function recent() {
  return sql`SELECT id FROM entries LIMIT 7`;
}
