import { query } from "@fixture/db";

export function findLabelledAccount(label: string) {
  return query("SELECT id FROM accounts WHERE replace(id::text, $tag$A  B$tag$, '') = $1 LIMIT 1", [label]);
}

function labelledAccountSql() {
  return "SELECT id FROM accounts WHERE replace(id::text, $tag$A  B$tag$, '') = $1 LIMIT 1";
}

export function findLabelledAccountThroughHelper(label: string) {
  return query(labelledAccountSql(), [label]);
}
