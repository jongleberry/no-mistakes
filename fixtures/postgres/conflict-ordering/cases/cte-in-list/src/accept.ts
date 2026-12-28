import { query } from '@example/db'
import sql from 'sql-template-strings'

export function addEvent(id: string) {
  return query(`INSERT INTO order_events (order_id, event_key)
    SELECT id, 'x' FROM orders WHERE id IN ($1)
    ON CONFLICT (order_id, event_key) DO NOTHING`, [id])
}

export function addLiteralEvent() {
  return query(`INSERT INTO order_events (order_id, event_key)
    SELECT id, 'x' FROM orders WHERE id IN ('a')
    ON CONFLICT (order_id, event_key) DO NOTHING`)
}

export function addTaggedEvent(eventKey: string) {
  return query(sql`INSERT INTO order_events (order_id, event_key)
    SELECT id, ${eventKey} FROM orders WHERE id IN ('a')
    ON CONFLICT (order_id, event_key) DO NOTHING`)
}
