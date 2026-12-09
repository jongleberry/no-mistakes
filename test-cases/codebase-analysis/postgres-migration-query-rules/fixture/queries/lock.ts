import { query } from "@fixture/db";

export function lockAccounts(ids: string[]) {
  return query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE", [ids]);
}

export function lockOneAccount(id: string, emails: string[]) {
  return query("SELECT id FROM accounts WHERE id = $1 AND email = ANY($2) FOR UPDATE", [id, emails]);
}

export function lockOrderedAccounts(ids: string[]) {
  return query("SELECT id FROM accounts WHERE id = ANY($1) ORDER BY display_name FOR UPDATE", [ids]);
}
