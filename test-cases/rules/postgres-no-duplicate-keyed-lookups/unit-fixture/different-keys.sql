
        SELECT o.id, b.name, s.name
        FROM orders o
        LEFT JOIN accounts b ON b.id = o.buyer_id
        LEFT JOIN accounts s ON s.id = o.seller_id;

        SELECT o.id, a1.name, a2.tier
        FROM orders o
        LEFT JOIN accounts a1 ON a1.id = pg_catalog.md5(CAST(o.raw_id IS NULL AS text))::text
        LEFT JOIN accounts a2 ON a2.id = pg_catalog.md5(CAST(o.raw_id IS NULL AS text))::varchar;

        SELECT o.id, b.postal_code, s.postal_code
        FROM orders o
        LEFT JOIN addresses b ON b.account_id = o.account_id AND b.kind = 'billing'
        LEFT JOIN addresses s ON s.account_id = o.account_id AND s.kind = 'shipping';
