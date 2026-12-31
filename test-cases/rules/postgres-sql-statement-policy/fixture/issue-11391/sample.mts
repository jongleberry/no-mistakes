import { query } from "db";
import { tables } from "./tables.mts";

export function sample() {
  const arms = tables.map(
    (t) =>
      `SELECT '${t}'::text AS parent_table, batch_id FROM (SELECT batch_id FROM ONLY ${t}__default ORDER BY batch_id LIMIT $1) AS sample`,
  );
  return query(`WITH samples AS (${arms.join(" UNION ALL ")}) SELECT * FROM samples`);
}

export function control() {
  return query(
    `WITH samples AS (${tables.map((t) => `SELECT '${t}'::text AS parent_table, batch_id FROM (SELECT batch_id FROM ONLY ${t}__default ORDER BY batch_id LIMIT $1) AS sample`).join(" UNION ALL ")}) SELECT * FROM samples`,
  );
}
