DELETE FROM accounts WHERE id IN (
    SELECT id FROM pg_catalog.unnest($1::uuid[]) WITH ORDINALITY c LIMIT 1
);
DELETE FROM accounts WHERE id IN (
    SELECT id FROM pg_catalog.unnest($1::uuid[]) AS id LIMIT 1
);
DELETE FROM accounts WHERE id IN (
    SELECT id FROM pg_catalog.unnest($1::accounts[]) c LIMIT 1
);
