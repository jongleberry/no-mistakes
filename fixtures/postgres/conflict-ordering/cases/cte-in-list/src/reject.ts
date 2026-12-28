import sql from 'sql-template-strings'
import { query, sql as fragments } from '@example/db'

export function addEvents(ids: string[]) {
  return query(sql`INSERT INTO order_events (order_id, event_key)
    SELECT id, 'x' FROM orders WHERE id IN (${ids})
    ON CONFLICT (order_id, event_key) DO NOTHING`)
}

export function touchOrders(ids: string[]) {
  return query(sql`WITH touched AS (
      UPDATE orders SET updated_at = now() WHERE id IN (${fragments.join(ids)}) RETURNING id
    )
    INSERT INTO order_events (order_id, event_key)
    SELECT id, 'x' FROM touched
    ON CONFLICT (order_id, event_key) DO NOTHING`)
}

export function removeOrders(ids: string[]) {
  const list = ids.map((_, i) => `$${i + 1}`).join(', ')
  return query(sql`WITH removed AS (
      DELETE FROM orders WHERE id IN (${list}) RETURNING id
    )
    INSERT INTO order_events (order_id, event_key)
    SELECT id, 'x' FROM removed
    ON CONFLICT (order_id, event_key) DO NOTHING`)
}

export function selectOrders(ids: string[]) {
  return query(sql`WITH selected AS (
      SELECT id FROM orders WHERE id IN (${fragments.join(ids)})
    )
    INSERT INTO order_events (order_id, event_key)
    SELECT id, 'x' FROM selected
    ON CONFLICT (order_id, event_key) DO NOTHING`)
}
