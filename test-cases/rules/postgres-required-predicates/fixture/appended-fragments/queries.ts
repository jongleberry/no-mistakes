import { externalFilter, sql } from "@example/db";
import type { TransactionQuery } from "@example/db/types";

function visible() {
  return sql` WHERE EXISTS (
    SELECT 1 FROM records r WHERE r.item_id = i.id AND i.deleted_at IS NULL
  )`;
}

function linked() {
  return sql` WHERE EXISTS (SELECT 1 FROM records r WHERE r.item_id = i.id)`;
}

export function list(query: TransactionQuery) {
  query(sql`SELECT i.id FROM items i`.append(visible()));
  query(sql`SELECT i.id FROM items i`.append(linked()));
  query(sql`SELECT i.id FROM items i`.append(externalFilter()));
  query(sql`SELECT i.id FROM items i`.append(sql`
    WHERE EXISTS (SELECT 1 FROM records i WHERE i.deleted_at IS NULL)`));
  query(sql`SELECT i.id FROM items i`.append(sql`
    WHERE EXISTS (SELECT 1 FROM records r WHERE i.deleted_at IS NULL OR r.active)`));
  query(sql`SELECT i.id FROM items i`.append(sql`
    WHERE EXISTS (SELECT count(*) FROM records r WHERE i.deleted_at IS NULL)`));
  query(sql`SELECT i.id FROM items i`.append(sql`
    WHERE EXISTS (SELECT 1 FROM records r WHERE i.deleted_at IS NULL UNION SELECT 1)`));
  query(sql`SELECT i.id FROM items i`.append(sql`
    WHERE EXISTS (SELECT 1 FROM records r)`));
  query(sql`SELECT i.id FROM items i`.append(sql`
    WHERE EXISTS (SELECT 1 FROM records WHERE deleted_at IS NULL)`));
  query(sql`SELECT * FROM items record_visibility_for_regional_inventory_entry_with_shared_pref1`.append(sql`
    WHERE EXISTS (SELECT 1 FROM records record_visibility_for_regional_inventory_entry_with_shared_pref2
      WHERE record_visibility_for_regional_inventory_entry_with_shared_pref1.deleted_at IS NULL)`));
}
