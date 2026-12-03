DELETE FROM accounts WHERE id IN (
    SELECT id FROM pg_catalog.unnest($1::uuid[]) WITH ORDINALITY c LIMIT 1
);
DELETE FROM accounts WHERE id IN (
    SELECT id FROM pg_catalog.unnest($1::uuid[]) AS id LIMIT 1
);
DELETE FROM accounts WHERE id IN (
    SELECT id FROM pg_catalog.unnest($1::accounts[]) c LIMIT 1
);

-- account_row has one UUID field, code.
DELETE FROM accounts WHERE id IN (
    SELECT id FROM unnest(ARRAY[ROW('00000000-0000-0000-0000-000000000001')::pg_temp.account_row]) LIMIT 1
);
DELETE FROM accounts WHERE id IN (
    SELECT id FROM pg_catalog.unnest(ARRAY[ROW('00000000-0000-0000-0000-000000000001')::pg_temp.account_row]) LIMIT 1
);
DELETE FROM accounts WHERE id IN (
    SELECT id FROM LATERAL unnest(ARRAY[ROW('00000000-0000-0000-0000-000000000001')::pg_temp.account_row]) AS u LIMIT 1
);
DELETE FROM accounts WHERE id IN (
    SELECT id FROM unnest(ARRAY[ROW('00000000-0000-0000-0000-000000000001')::pg_temp.account_row]) AS u(id) LIMIT 1
);
DELETE FROM accounts WHERE id IN (
    SELECT id FROM pg_catalog.unnest(ARRAY[ROW('00000000-0000-0000-0000-000000000001')::pg_temp.account_row]) AS u(id) LIMIT 1
);

-- The outer column takes precedence over an unresolved function's whole-row alias.
DELETE FROM accounts WHERE id IN (
    SELECT id FROM unnest(ARRAY[ROW('00000000-0000-0000-0000-000000000001')::pg_temp.account_row]) AS id LIMIT 1
);
DELETE FROM accounts WHERE id IN (
    SELECT id FROM pg_catalog.unnest(ARRAY[ROW('00000000-0000-0000-0000-000000000001')::pg_temp.account_row]) AS id LIMIT 1
);
