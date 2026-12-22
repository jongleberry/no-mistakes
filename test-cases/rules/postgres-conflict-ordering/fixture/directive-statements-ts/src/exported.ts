import { query } from "@example/db";

/* deadlock-safe: caller orders batch keys */
export const exported_above =
  query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");

/* deadlock-safe: caller orders batch keys */ export const exported_same =
  query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");

export const exported_inside =
  query(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");

export const exported_after =
  query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"); /* deadlock-safe: caller orders batch keys */

/* deadlock-safe: caller orders batch keys */

export const exported_gap =
  query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");

/* deadlock-safe: caller orders batch keys */
// Keep the batch together.
export const exported_comment =
  query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
