UPDATE orders SET (note, details) = ($1, jsonb_build_object('accountId', $2)) WHERE id = $3;

INSERT INTO orders (id, note) VALUES ($1, $2)
ON CONFLICT (id) DO UPDATE
SET (note, details) = (EXCLUDED.note, jsonb_build_object('accountId', $3));

-- Clean: the same list writes the foreign key column.
UPDATE orders
SET (account_id, details) = ($1, jsonb_build_object('accountId', $1))
WHERE id = $2;

-- Clean: no key looks like a row identifier.
UPDATE orders SET (note, details) = ($1, jsonb_build_object('total', 10)) WHERE id = $2;
