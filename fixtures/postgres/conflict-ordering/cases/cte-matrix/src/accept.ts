import { query } from '@example/db'

query(`WITH x AS (UPDATE orders SET updated_at = now() WHERE id = $1 RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (DELETE FROM orders WHERE id = $1 RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS NOT MATERIALIZED (SELECT id FROM orders WHERE id = $1)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (UPDATE orders SET updated_at = now() WHERE external_id = $1::uuid RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (DELETE FROM orders WHERE external_id = $1::uuid RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS NOT MATERIALIZED (SELECT id FROM orders WHERE external_id = $1::uuid)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (UPDATE orders SET updated_at = now() WHERE tenant_id = $1 AND ref = $2 RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (DELETE FROM orders WHERE tenant_id = $1 AND ref = $2 RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS NOT MATERIALIZED (SELECT id FROM orders WHERE tenant_id = $1 AND ref = $2)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (UPDATE orders SET updated_at = now() WHERE id = '00000000-0000-0000-0000-000000000001' RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $1 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null])

query(`WITH x AS (DELETE FROM orders WHERE id = '00000000-0000-0000-0000-000000000001' RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $1 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null])

query(`WITH x AS NOT MATERIALIZED (SELECT id FROM orders WHERE id = '00000000-0000-0000-0000-000000000001')
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $1 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null])

query(`WITH x AS (UPDATE orders SET updated_at = now() WHERE id IN ($1) RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (DELETE FROM orders WHERE id IN ($1) RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS NOT MATERIALIZED (SELECT id FROM orders WHERE id IN ($1))
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (UPDATE orders o SET updated_at = now() FROM items i WHERE o.id = $1 RETURNING o.id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (DELETE FROM orders o USING items i WHERE o.id = $1 RETURNING o.id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (SELECT id FROM orders LIMIT 1), y AS (SELECT id FROM x)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $1 FROM y x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null])

query(`WITH x AS (SELECT id FROM orders LIMIT 1)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $1 FROM x JOIN items i ON i.id = x.id
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null])

query(`WITH x AS (INSERT INTO owners (id) SELECT id FROM orders LIMIT 1 RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $1 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null])

query(`WITH x AS (INSERT INTO owners (id) VALUES ($1) RETURNING id)
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])

query(`WITH x AS (SELECT $1::uuid AS id WHERE EXISTS (SELECT 1 FROM items))
  INSERT INTO order_events (order_id, event_key)
  SELECT x.id, $2 FROM x
  ON CONFLICT (order_id, event_key) DO NOTHING`, [null, null])
