UPDATE orders SET (note, details) = ROW($1, jsonb_build_object('accountId', $2)) WHERE id = $3;

-- PostgreSQL accepts one listed column only with ROW or a query.
UPDATE orders
SET (details) = ROW('{"accountId": "a1"}'::jsonb)
WHERE id = $1;

INSERT INTO orders (id, note) VALUES ($1, $2)
ON CONFLICT (id) DO UPDATE
SET (note, details) = ROW(EXCLUDED.note, jsonb_build_object('accountId', $3));

-- Clean: the same list writes the foreign key column.
UPDATE orders
SET (account_id, details) = ROW($1, jsonb_build_object('accountId', $1))
WHERE id = $2;

-- Clean: no key looks like a row identifier.
UPDATE orders SET (note, details) = ROW($1, jsonb_build_object('total', 10)) WHERE id = $2;

-- Not read: a query or a function of the same name gives the row.
UPDATE orders SET (note, details) = (SELECT $1, details FROM orders WHERE id = $2) WHERE id = $3;
UPDATE orders SET (note, details) = "row"($1, jsonb_build_object('accountId', $2)) WHERE id = $3;
