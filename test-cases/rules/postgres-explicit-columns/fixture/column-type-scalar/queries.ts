import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

query(`SELECT (payload).* FROM envelopes`);

export function filtered(extra?: SQLStatement) {
  const q = sql`SELECT (payload).* FROM envelopes WHERE true`;
  if (extra) q.append(extra);
  // no-mistakes-disable-next-line postgres-explicit-columns -- isolate the fragment from the opaque call
  return query(q);
}

query(`SELECT (relname).* FROM pg_catalog.pg_class`);
