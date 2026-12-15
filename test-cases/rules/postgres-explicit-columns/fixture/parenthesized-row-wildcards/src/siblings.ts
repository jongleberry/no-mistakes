import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

query(`SELECT (address).* FROM contacts AS c CROSS JOIN uncataloged AS u`);

query(`SELECT (payload).* FROM uncataloged AS u CROSS JOIN envelopes AS e`);

query(`WITH u AS (SELECT 1 AS n) SELECT (address).* FROM contacts AS c CROSS JOIN u`);

query(`SELECT l.* FROM contacts AS c CROSS JOIN uncataloged AS u CROSS JOIN LATERAL (SELECT (address).*) AS l`);

query(`SELECT (address).* FROM contacts AS c CROSS JOIN widgets AS w`);

query(`SELECT (payload).* FROM envelopes AS e CROSS JOIN widgets AS w`);

query(`SELECT l.* FROM uncataloged AS u CROSS JOIN LATERAL (SELECT (address).* FROM contacts AS c) AS l`);

export function fragmentUnknownSibling(extra?: SQLStatement) {
  const q = sql`SELECT (payload).* FROM envelopes AS e CROSS JOIN uncataloged AS u WHERE true`;
  if (extra) q.append(extra);
  return query(q);
}
