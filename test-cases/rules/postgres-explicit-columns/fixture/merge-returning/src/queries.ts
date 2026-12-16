import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

query(`DELETE FROM widgets RETURNING *`);
query(`MERGE INTO widgets w USING incoming i ON w.id = i.id
  WHEN MATCHED THEN DELETE
  RETURNING *`);
query(`MERGE INTO widgets w USING incoming i ON w.id = i.id
  WHEN MATCHED THEN DELETE RETURNING w.*, (i).*`);
query(`WITH changed AS (
  MERGE INTO widgets w USING incoming i ON w.id = i.id
  WHEN MATCHED THEN DELETE RETURNING (w).*, i.*
) SELECT 1 FROM changed`);
export function fragment(extra: SQLStatement) {
  const q = sql`MERGE INTO widgets w USING incoming i ON w.id = i.id
    WHEN MATCHED THEN DELETE RETURNING i.*, (w).*`;
  q.append(sql`, `);
  q.append(extra);
  return query(q);
}
