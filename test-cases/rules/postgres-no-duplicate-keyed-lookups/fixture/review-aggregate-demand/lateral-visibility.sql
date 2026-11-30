SELECT (SELECT pg_catalog.to_jsonb(later.*)
        FROM (VALUES (1)) earlier(id)
        CROSS JOIN LATERAL (SELECT pg_catalog.to_jsonb(earlier.*)) input
        CROSS JOIN (VALUES (2)) later(id))
FROM (VALUES (3)) ancestor(id);

SELECT (SELECT pg_catalog.to_jsonb(later.*)
        FROM (VALUES (1)) earlier(id)
        CROSS JOIN (SELECT pg_catalog.to_jsonb(ancestor.*)) input
        CROSS JOIN (VALUES (2)) later(id))
FROM (VALUES (3)) ancestor(id);

SELECT (SELECT pg_catalog.to_jsonb(earlier.*)
        FROM (VALUES (1)) earlier(id)
        CROSS JOIN (VALUES (2)) other(id)) FROM (VALUES (3)) ancestor(id);
