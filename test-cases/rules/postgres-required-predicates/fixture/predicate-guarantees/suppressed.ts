import { sql } from "@example/db";
import type { TransactionQuery } from "@example/db/types";

export function lookup(query: TransactionQuery) {
  return query(sql`
    SELECT i.id
    -- no-mistakes-disable-next-line postgres-required-predicates
    FROM records r
    LEFT JOIN records p ON p.id = r.parent_id
    JOIN items i ON i.id = COALESCE(p.item_id, r.item_id)
    WHERE r.deleted_at IS NULL AND i.merged_into_item_id IS NULL
  `);
}

export function copy(query: TransactionQuery, id: number, action: string) {
  return query(sql`
    WITH copied AS (
      INSERT INTO copies (id)
      -- no-mistakes-disable-next-line postgres-required-predicates
      SELECT id FROM items
      WHERE id = ${id} AND merged_into_item_id IS NULL
        AND (deleted_at IS NULL OR ${action}::action_kind = 'delete')
      RETURNING id
    )
    SELECT id FROM copied
  `);
}
