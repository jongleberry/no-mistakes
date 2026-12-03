DELETE FROM accounts AS a
WHERE a.id IN (SELECT a.value FROM jsonb_each(a.payload) AS a LIMIT 1);

DELETE FROM accounts AS a
WHERE a.id IN (SELECT a.value FROM LATERAL jsonb_each(a.payload) AS a LIMIT 1);

DELETE FROM accounts
WHERE id IN (SELECT s.id FROM generate_series(1, id) AS s(id) LIMIT 1);

DELETE FROM accounts AS a
WHERE a.id IN (SELECT a.value FROM jsonb_each($1::jsonb) AS a LIMIT 1);

DELETE FROM accounts AS a
WHERE a.id IN (
    SELECT x.value
    FROM (SELECT $1::jsonb AS payload) AS a
    CROSS JOIN jsonb_each(a.payload) AS x
    LIMIT 1
);

DELETE FROM accounts AS a
WHERE a.id IN (
    SELECT s.id
    FROM generate_series(1, a.id) AS s(id)
    CROSS JOIN (VALUES (1)) AS a(id)
    LIMIT 1
);
