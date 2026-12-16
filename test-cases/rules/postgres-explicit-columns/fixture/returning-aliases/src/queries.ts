import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

query(`MERGE INTO widgets w USING incoming i ON w.id = i.id WHEN MATCHED THEN DELETE RETURNING old.*,
  new.*,
  *`);
query(`INSERT INTO widgets VALUES (1) RETURNING old.*,
  new.*,
  *`);
query(`UPDATE widgets SET id = 1 FROM incoming AS old RETURNING old.*,
  new.*,
  *`);
query(`DELETE FROM widgets USING incoming AS new RETURNING old.*,
  new.*,
  *`);
query(`UPDATE widgets SET id = 1 RETURNING WITH (OLD AS before_row, NEW AS after_row) before_row.*,
  after_row.*`);
query(`DELETE FROM widgets RETURNING old.*`);
query(`INSERT INTO widgets VALUES (1) RETURNING new.*`);
query(`MERGE INTO widgets w USING incoming i ON w.id = i.id WHEN MATCHED THEN DELETE RETURNING old.*`);
query(`SELECT old.*, new.* FROM widgets`);
export function fragment(extra: SQLStatement) {
  const q = sql`MERGE INTO widgets w USING incoming i ON w.id = i.id
    WHEN MATCHED THEN DELETE RETURNING old.*,
    new.*,
    i.*,
    *`;
  q.append(sql`, `);
  q.append(extra);
  return query(q);
}

query(`UPDATE widgets SET id = u.id FROM unnest(ARRAY[1]) AS u(id) RETURNING new.*`);
query(`DELETE FROM widgets USING (SELECT 1) RETURNING old.*`);
export function appended(extra: SQLStatement) {
  const q = sql`UPDATE widgets SET id = 1 FROM incoming AS old WHERE `;
  q.append(extra);
  q.append(sql` RETURNING old.*,
    new.*`);
  return query(q);
}

export function mergeAppend(extra: SQLStatement) {
  const q = sql`MERGE INTO widgets w USING incoming AS old ON w.id = old.id WHEN MATCHED AND `;
  q.append(extra);
  q.append(sql` THEN DELETE `);
  q.append(sql` RETURNING old.*,
    new.*`);
  return query(q);
}

export function appendedAliases(extra: SQLStatement) {
  const q = sql`UPDATE widgets SET id = 1 WHERE `;
  q.append(extra);
  q.append(sql` RETURNING WITH (OLD AS prior) prior.*,
    new.*,
    unrelated.*`);
  return query(q);
}

export function appendedPeer(extra: SQLStatement) {
  const q = sql`UPDATE widgets SET id = 1 FROM incoming AS new WHERE `;
  q.append(extra);
  q.append(sql` RETURNING WITH (OLD AS prior) prior.*,
    new.*`);
  return query(q);
}
