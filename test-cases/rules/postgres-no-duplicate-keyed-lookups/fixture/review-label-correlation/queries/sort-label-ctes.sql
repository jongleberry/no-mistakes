SELECT (
    SELECT jsonb_agg(z.*) FILTER (
        WHERE EXISTS (
            WITH c(score) AS (VALUES (1))
            SELECT (SELECT c.* FROM c) ORDER BY score
        )
    )
    FROM (VALUES (2)) z(score)
)
FROM (VALUES (1)) o(x);
