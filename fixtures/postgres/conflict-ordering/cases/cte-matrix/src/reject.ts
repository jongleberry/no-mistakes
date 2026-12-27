import { query } from '@example/db'

query(`WITH x AS (UPDATE orders SET updated_at = now() WHERE tenant_id = $1 RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (DELETE FROM orders WHERE tenant_id = $1 RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS NOT MATERIALIZED (SELECT id FROM orders WHERE tenant_id = $1)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (UPDATE orders SET updated_at = now() WHERE draft_id = $1 RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (DELETE FROM orders WHERE draft_id = $1 RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS NOT MATERIALIZED (SELECT id FROM orders WHERE draft_id = $1)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (UPDATE orders SET updated_at = now() WHERE code = $1 RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (DELETE FROM orders WHERE code = $1 RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS NOT MATERIALIZED (SELECT id FROM orders WHERE code = $1)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (UPDATE orders SET updated_at = now() WHERE external_id IS NOT DISTINCT FROM $1 RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (DELETE FROM orders WHERE external_id IS NOT DISTINCT FROM $1 RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS NOT MATERIALIZED (SELECT id FROM orders WHERE external_id IS NOT DISTINCT FROM $1)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (UPDATE orders SET updated_at = now() WHERE id = ANY($1) RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (DELETE FROM orders WHERE id = ANY($1) RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS NOT MATERIALIZED (SELECT id FROM orders WHERE id = ANY($1))
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (UPDATE orders SET updated_at = now() WHERE id IN ($1, $2) RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (DELETE FROM orders WHERE id IN ($1, $2) RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS NOT MATERIALIZED (SELECT id FROM orders WHERE id IN ($1, $2))
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (UPDATE orders SET updated_at = now() WHERE id = $1 OR customer_id = $1 RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (DELETE FROM orders WHERE id = $1 OR customer_id = $1 RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS NOT MATERIALIZED (SELECT id FROM orders WHERE id = $1 OR customer_id = $1)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (UPDATE orders SET updated_at = now() WHERE id::text = $1 RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (DELETE FROM orders WHERE id::text = $1 RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS NOT MATERIALIZED (SELECT id FROM orders WHERE id::text = $1)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (UPDATE orders o SET updated_at = now() FROM items i WHERE o.id = i.id RETURNING o.id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $1 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null])

query(`WITH x AS (DELETE FROM orders o USING items i WHERE o.id = i.id RETURNING o.id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $1 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null])

query(`WITH x AS (SELECT id FROM orders), y AS (SELECT id FROM x)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $1 FROM y x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null])

query(`WITH x AS (SELECT id FROM orders)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $1 FROM x JOIN items i ON i.id = x.id
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null])

query(`WITH x AS (INSERT INTO owners (id) SELECT id FROM orders RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $1 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null])

query(`WITH x AS (INSERT INTO owners (id) VALUES ($1), ($2) RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (SELECT id FROM orders WHERE EXISTS (SELECT 1 FROM items))
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $1 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null])

query(`WITH x AS (SELECT unnest(ARRAY[id,id]) AS id FROM orders WHERE id = $1)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (SELECT id FROM orders LIMIT 1)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $1 FROM x CROSS JOIN items
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null])

query(`WITH x AS (SELECT id FROM orders LIMIT 1)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x CROSS JOIN items i WHERE i.id = ANY($1)
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (SELECT id FROM orders WHERE id = $1 ORDER BY generate_series(1, 2))
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (SELECT $1::uuid AS id GROUP BY GROUPING SETS ((), ()))
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (SELECT id FROM orders WHERE id = $1 UNION ALL SELECT id FROM orders WHERE id = $2)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (SELECT id FROM orders LIMIT 1)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $1 FROM x ORDER BY generate_series(1, 2)
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null])

query(`WITH x AS (SELECT id FROM orders LIMIT 1)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x CROSS JOIN orders o WHERE o.id = ANY($1)
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (WITH nested AS (SELECT id FROM orders) SELECT id FROM nested)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $1 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null])

query(`WITH x AS (SELECT id FROM orders LIMIT 1)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $1 FROM x LEFT JOIN items i ON true
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null])
