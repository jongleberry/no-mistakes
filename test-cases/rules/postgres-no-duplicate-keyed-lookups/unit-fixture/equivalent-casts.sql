SELECT
            o.id,
            p.display_name,
            (SELECT p2.avatar_url FROM profiles p2 WHERE p2.id = CAST(pg_catalog.md5(CAST(o.owner_id IS NULL AS text)) AS uuid))
        FROM orders o
        LEFT JOIN profiles p ON p.id = pg_catalog.md5(CAST(o.owner_id IS NULL AS text))::uuid
