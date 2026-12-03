SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v(id, display_name, silent)
JOIN LATERAL (
    SELECT 1 AS id
    FROM pg_catalog.jsonb_path_query('{}'::jsonb, '$'::jsonpath, silent => true)
) d USING (id);

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v(id, display_name, silent)
JOIN LATERAL (
    SELECT 1 AS id
    FROM pg_catalog.jsonb_path_query('{}'::jsonb, '$'::jsonpath, silent => v.silent)
) d USING (id);

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v(id, display_name, silent)
JOIN LATERAL (
    SELECT 1 AS id
    WHERE pg_catalog.jsonb_path_exists('{}'::jsonb, '$'::jsonpath, silent => true)
) d USING (id);

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v(id, display_name, silent)
JOIN LATERAL (
    SELECT 1 AS id
    WHERE pg_catalog.jsonb_path_exists('{}'::jsonb, '$'::jsonpath, silent => v.silent)
) d USING (id);
