import sql, { type SQLStatement } from "sql-template-strings";
import { read } from "@example/db";

function finish(seed: SQLStatement, extra?: { clause: SQLStatement; rank?: number }) {
  if (extra) seed.append(extra.clause);
  return seed;
}

async function check() {
  const base = sql`SELECT id FROM shelves FOR UPDATE`;
  const pending = read(base);
  await pending;
  await read(base);
  await read(finish(sql`SELECT id FROM books`, { clause: sql` FOR UPDATE`, rank: 1 }));
  await read(finish(sql`SELECT id FROM books`, undefined));
}
