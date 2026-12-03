DELETE FROM accounts WHERE id IN (
    SELECT id
    FROM pg_catalog.jsonb_path_query('[1]'::jsonb, '$[*]', silent => true) AS j
    LIMIT 1
);
