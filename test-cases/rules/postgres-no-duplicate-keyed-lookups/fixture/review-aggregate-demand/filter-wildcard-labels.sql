SELECT (
    SELECT jsonb_agg(o.*) FILTER (WHERE EXISTS (SELECT o.* ORDER BY x))
    FROM (VALUES (2)) z(x)
)
FROM (VALUES (1)) o(x);

SELECT (
    SELECT jsonb_agg(o.*) FILTER (WHERE EXISTS (SELECT (o.*) ORDER BY x))
    FROM (VALUES (2)) z(x)
)
FROM (VALUES (1)) o(x);

SELECT (
    SELECT jsonb_agg(o.*) FILTER (WHERE EXISTS (SELECT (o.*) ORDER BY x + 0))
    FROM (VALUES (2)) z(x)
)
FROM (VALUES (1)) o(x);

SELECT (
    SELECT jsonb_agg(o.*) FILTER (WHERE EXISTS (SELECT o.* ORDER BY x + 0))
    FROM (VALUES (2)) z(x)
)
FROM (VALUES (1)) o(x);

SELECT (
    SELECT jsonb_agg(o.*) FILTER (
        WHERE EXISTS (SELECT i.* FROM (VALUES (2)) i(y) ORDER BY x)
    )
    FROM (VALUES (2)) z(x)
)
FROM (VALUES (1)) o(x);

SELECT (
    SELECT jsonb_agg(o.*) FILTER (
        WHERE EXISTS (SELECT * FROM (VALUES (2)) i(x) ORDER BY x)
    )
    FROM (VALUES (2)) z(x)
)
FROM (VALUES (1)) o(x);
