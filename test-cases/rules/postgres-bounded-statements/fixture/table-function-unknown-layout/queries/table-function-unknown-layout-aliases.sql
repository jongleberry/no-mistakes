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

DELETE FROM accounts WHERE id IN (
    SELECT id
    FROM pg_catalog.unnest(ARRAY[1 + 0]) AS id(value)
    LIMIT 1
);

DELETE FROM accounts WHERE id IN (
    SELECT id
    FROM UNNEST(ARRAY[1 + 0]) AS id(value)
    LIMIT 1
);

DELETE FROM accounts WHERE id IN (
    SELECT id
    FROM pg_catalog.unnest(ARRAY[ROW('00000000-0000-0000-0000-000000000001')]::account_row[]) AS id
    LIMIT 1
);

DELETE FROM accounts WHERE id IN (
    SELECT id
    FROM UNNEST(ARRAY[ROW('00000000-0000-0000-0000-000000000001')]::account_row[]) AS id
    LIMIT 1
);

DELETE FROM accounts;
