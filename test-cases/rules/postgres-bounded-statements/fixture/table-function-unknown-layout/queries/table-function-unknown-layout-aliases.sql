DELETE FROM accounts WHERE id IN (
    SELECT u
    FROM pg_catalog.unnest(ARRAY[1 + 0]) AS u
    LIMIT 1
);

DELETE FROM accounts WHERE id IN (
    SELECT u
    FROM UNNEST(ARRAY[1 + 0]) AS u
    LIMIT 1
);

DELETE FROM accounts;
