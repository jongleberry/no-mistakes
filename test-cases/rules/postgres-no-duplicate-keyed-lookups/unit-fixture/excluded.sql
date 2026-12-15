
        SELECT o.id, a1.name, a2.tier
        FROM orders o
        LEFT JOIN accounts a1 ON a1.id = coalesce(o.override_id, uuidv4())
        LEFT JOIN accounts a2 ON a2.id = coalesce(o.override_id, uuidv4());

        SELECT o.id, a1.name, a2.tier
        FROM orders o
        LEFT JOIN accounts a1 ON a1.id = coalesce(o.override_id, uuidv7())
        LEFT JOIN accounts a2 ON a2.id = coalesce(o.override_id, uuidv7());

        SELECT o.id,
            (SELECT a1.name FROM accounts a1 WHERE a1.id = app.next_lookup_id(o.id)),
            (SELECT a2.tier FROM accounts a2 WHERE a2.id = app.next_lookup_id(o.id))
        FROM orders o;

        SELECT o.id, a1.name, a2.tier
        FROM orders o
        LEFT JOIN accounts a1 ON a1.id = o.raw_id::"Key"
        LEFT JOIN accounts a2 ON a2.id = o.raw_id::"key";

        SELECT o.id,
            (SELECT a1.name FROM accounts a1 WHERE a1.id = o.account_id LIMIT 0),
            (SELECT a2.tier FROM accounts a2 WHERE a2.id = o.account_id LIMIT 1)
        FROM orders o;

        SELECT o.id, a.name, b.tier
        FROM orders o
        LEFT JOIN accounts a(id, other) ON a.id = o.account_id
        LEFT JOIN accounts b(other, id) ON b.id = o.account_id;

        SELECT o.id, a.name,
            (SELECT json_object_agg_strict(a2.k, a2.v) FROM accounts a2 WHERE a2.id = o.account_id),
            (SELECT jsonb_object_agg_unique(a3.k, a3.v) FROM accounts a3 WHERE a3.id = o.account_id)
        FROM orders o
        LEFT JOIN accounts a ON a.id = o.account_id;

        UPDATE orders o
        SET account_id = o.account_id + 1,
            cached_name = (SELECT a1.name FROM accounts a1 WHERE a1.id = o.account_id)
        RETURNING (SELECT a2.tier FROM accounts a2 WHERE a2.id = o.account_id);

        SELECT o.id, a.name, b.tier
        FROM orders o
        RIGHT JOIN accounts a USING (account_id)
        LEFT JOIN accounts b USING (account_id);
