import { query } from "@example/db";
import { suppressedViewSql } from "./helper";

// no-mistakes-disable-next-line postgres-no-duplicate-keyed-lookups
void query(suppressedViewSql());

void query(
  // no-mistakes-disable-next-line postgres-no-duplicate-keyed-lookups
  suppressedViewSql(),
);

// no-mistakes-disable-next-line postgres-no-duplicate-keyed-lookups
void query(
  `SELECT v.name FROM notes n JOIN view_inline_suppressed v ON v.id = n.owner_id`,
);
