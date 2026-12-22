import { query } from "@example/db";

/* deadlock-safe: caller orders batch keys */
export const exported_above =
  query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");

/* deadlock-safe: caller orders batch keys */ export const exported_same =
  query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");

export const exported_inside =
  query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");

export const exported_after =
  query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); /* deadlock-safe: caller orders batch keys */

/* deadlock-safe: caller orders batch keys */

export const exported_gap =
  query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");

/* deadlock-safe: caller orders batch keys */
// Keep the batch together.
export const exported_comment =
  query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
