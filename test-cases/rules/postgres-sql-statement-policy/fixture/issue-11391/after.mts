import { query } from "db";
import { tables } from "./tables.mts";

export function after() {
  const arms = tables.map(
    (t) =>
      `SELECT '${t}'::text AS parent_table, batch_id FROM (SELECT batch_id FROM ONLY ${t}__default ORDER BY batch_id LIMIT $1) AS sample`,
  );
  const result = query(`WITH samples AS (${arms.join(" UNION ALL ")}) SELECT * FROM samples`);
  arms.reverse();
  return result;
}
