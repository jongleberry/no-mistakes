DELETE FROM accounts AS a
WHERE a.id IN (SELECT (a.value #>> '{}')::uuid FROM jsonb_each(a.payload) AS a LIMIT 1);

DELETE FROM accounts AS a
WHERE a.id IN (SELECT (a.value #>> '{}')::uuid FROM LATERAL jsonb_each(a.payload) AS a LIMIT 1);

DELETE FROM accounts
WHERE id IN (
    SELECT lpad(s.id::text, 32, '0')::uuid
    FROM generate_series(1, length(id::text)) AS s(id)
    LIMIT 1
);

DELETE FROM accounts AS a
WHERE a.id IN (
    SELECT (a.value #>> '{}')::uuid
    FROM jsonb_each('{"id":"00000000-0000-0000-0000-000000000001"}'::jsonb) AS a
    LIMIT 1
);

DELETE FROM accounts AS a
WHERE a.id IN (
    SELECT (x.value #>> '{}')::uuid
    FROM (SELECT '{"id":"00000000-0000-0000-0000-000000000001"}'::jsonb AS payload) AS a
    CROSS JOIN jsonb_each(a.payload) AS x
    LIMIT 1
);

DELETE FROM accounts AS a
WHERE a.id IN (
    SELECT lpad(s.id::text, 32, '0')::uuid
    FROM generate_series(1, length(a.id::text)) AS s(id)
    CROSS JOIN (VALUES (1)) AS a(id)
    LIMIT 1
);

DELETE FROM accounts WHERE id IN (
    SELECT id FROM pg_catalog.pg_options_to_table(ARRAY['x=y']) AS f(n) LIMIT 1
);

DELETE FROM accounts WHERE id IN (
    SELECT n::uuid
    FROM pg_catalog.pg_options_to_table(ARRAY['00000000-0000-0000-0000-000000000001=y']) AS f(n)
    LIMIT 1
);

DELETE FROM accounts WHERE id IN (
    SELECT f.value
    FROM (VALUES (1)),
         LATERAL jsonb_to_record(jsonb_build_object('value', id)) AS f(value uuid)
    LIMIT 1
);

DELETE FROM accounts WHERE id IN (
    SELECT f.value
    FROM (VALUES (1)),
         (VALUES ('00000000-0000-0000-0000-000000000001'::uuid)) AS local_ids(id)
         CROSS JOIN LATERAL jsonb_to_record(jsonb_build_object('value', id)) AS f(value uuid)
    LIMIT 1
);

DELETE FROM accounts WHERE id IN (
    SELECT id FROM pg_catalog.pg_options_to_table(ARRAY['x=y']) AS f LIMIT 1
);

DELETE FROM accounts WHERE id IN (
    SELECT id FROM pg_catalog.pg_options_to_table(ARRAY['x=y']) LIMIT 1
);

DELETE FROM accounts WHERE id IN (
    SELECT key::uuid
    FROM jsonb_each('{"00000000-0000-0000-0000-000000000001":true}'::jsonb)
    LIMIT 1
);
