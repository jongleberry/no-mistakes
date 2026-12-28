import { query } from '@example/db'

query(`WITH valid_item AS MATERIALIZED (
  SELECT id FROM items WHERE id = $2 LIMIT 1
),
account AS MATERIALIZED (
  SELECT id, owner_id FROM accounts WHERE id = $1 LIMIT 1
),
new_owner AS (
  INSERT INTO owners (id)
  SELECT uuidv7() WHERE EXISTS (SELECT count(*) FROM account WHERE owner_id IS NULL)
  RETURNING id
),
updated_account AS (
  UPDATE accounts SET owner_id = new_owner.id FROM new_owner
  WHERE accounts.id = $1 RETURNING new_owner.id
),
owner AS MATERIALIZED (
  SELECT owner_id AS id FROM account WHERE owner_id IS NOT NULL
  UNION ALL
  SELECT id FROM updated_account
)
INSERT INTO owner_items (owner_id, item_id, idempotency_key)
SELECT owner.id, valid_item.id, $3::uuid FROM owner CROSS JOIN valid_item
ON CONFLICT (owner_id, idempotency_key) WHERE idempotency_key IS NOT NULL DO NOTHING
RETURNING id`, [null, null, null])

query(`WITH valid_item AS MATERIALIZED (
  SELECT id FROM items WHERE id = $2 LIMIT 1
),
account AS MATERIALIZED (
  SELECT id, owner_id FROM accounts WHERE id = $1 LIMIT 1
),
new_owner AS (
  INSERT INTO owners (id)
  SELECT uuidv7() WHERE EXISTS (SELECT 1 FROM account WHERE id IS NULL)
  RETURNING id
),
updated_account AS (
  UPDATE accounts SET owner_id = new_owner.id FROM new_owner
  WHERE accounts.id = $1 RETURNING new_owner.id
),
owner AS MATERIALIZED (
  SELECT owner_id AS id FROM account WHERE owner_id IS NOT NULL
  UNION ALL
  SELECT id FROM updated_account
)
INSERT INTO owner_items (owner_id, item_id, idempotency_key)
SELECT owner.id, valid_item.id, $3::uuid FROM owner CROSS JOIN valid_item
ON CONFLICT (owner_id, idempotency_key) WHERE idempotency_key IS NOT NULL DO NOTHING
RETURNING id`, [null, null, null])

query(`WITH valid_item AS MATERIALIZED (
  SELECT id FROM items WHERE id = $2 LIMIT 1
),
account AS NOT MATERIALIZED (
  SELECT id, owner_id FROM accounts WHERE id = $1 LIMIT 1
),
new_owner AS (
  INSERT INTO owners (id)
  SELECT uuidv7() WHERE EXISTS (SELECT 1 FROM account WHERE owner_id IS NULL)
  RETURNING id
),
updated_account AS (
  UPDATE accounts SET owner_id = new_owner.id FROM new_owner
  WHERE accounts.id = $1 RETURNING new_owner.id
),
owner AS MATERIALIZED (
  SELECT owner_id AS id FROM account WHERE owner_id IS NOT NULL
  UNION ALL
  SELECT id FROM updated_account
)
INSERT INTO owner_items (owner_id, item_id, idempotency_key)
SELECT owner.id, valid_item.id, $3::uuid FROM owner CROSS JOIN valid_item
ON CONFLICT (owner_id, idempotency_key) WHERE idempotency_key IS NOT NULL DO NOTHING
RETURNING id`, [null, null, null])

query(`WITH valid_item AS MATERIALIZED (
  SELECT id FROM items WHERE id = $2 LIMIT 1
),
account AS MATERIALIZED (
  SELECT id, owner_id FROM accounts WHERE id = $1 LIMIT 1
),
new_owner AS (
  INSERT INTO owners (id)
  SELECT uuidv7() WHERE EXISTS (SELECT 1 FROM account WHERE owner_id IS NULL)
  RETURNING id
),
updated_account AS (
  UPDATE accounts SET owner_id = new_owner.id FROM new_owner
  WHERE accounts.owner_id IS NULL RETURNING new_owner.id
),
owner AS MATERIALIZED (
  SELECT owner_id AS id FROM account WHERE owner_id IS NOT NULL
  UNION ALL
  SELECT id FROM updated_account
)
INSERT INTO owner_items (owner_id, item_id, idempotency_key)
SELECT owner.id, valid_item.id, $3::uuid FROM owner CROSS JOIN valid_item
ON CONFLICT (owner_id, idempotency_key) WHERE idempotency_key IS NOT NULL DO NOTHING
RETURNING id`, [null, null, null])

query(`WITH valid_item AS MATERIALIZED (
  SELECT id FROM items WHERE id = $2 LIMIT 1
),
account AS MATERIALIZED (
  SELECT id, owner_id FROM accounts WHERE id = $1 LIMIT 1
),
new_owner AS (
  INSERT INTO owners (id)
  SELECT uuidv7() WHERE EXISTS (SELECT 1 FROM account WHERE owner_id IS NULL)
  RETURNING id
),
updated_account AS (
  UPDATE accounts SET owner_id = new_owner.id FROM new_owner
  WHERE accounts.id = $1 RETURNING new_owner.id
),
owner AS MATERIALIZED (
  SELECT owner_id AS id FROM account WHERE owner_id IS NULL
  UNION ALL
  SELECT id FROM updated_account
)
INSERT INTO owner_items (owner_id, item_id, idempotency_key)
SELECT owner.id, valid_item.id, $3::uuid FROM owner CROSS JOIN valid_item
ON CONFLICT (owner_id, idempotency_key) WHERE idempotency_key IS NOT NULL DO NOTHING
RETURNING id`, [null, null, null])
