import { query } from "db";
import { tables } from "./other.mts";

export function escape(unknown: (values: string[]) => void) {
  const arms = tables.map(
    (t) =>
      `SELECT '${t}'::text AS parent_table, batch_id FROM (SELECT batch_id FROM ONLY ${t}__default ORDER BY batch_id LIMIT $1) AS sample`,
  );
  unknown(arms);
  return query(`WITH samples AS (${arms.join(" UNION ALL ")}) SELECT * FROM samples`);
}
