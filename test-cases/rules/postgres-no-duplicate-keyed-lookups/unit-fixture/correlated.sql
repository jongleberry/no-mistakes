
        SELECT
            o.id,
            a.display_name,
            (SELECT COUNT(*) FROM accounts a2 WHERE a2.id = o.account_id),
            (SELECT SUM(a3.credits) FROM accounts a3 WHERE a3.id = o.account_id)
        FROM orders o
        LEFT JOIN accounts a ON a.id = o.account_id
        WHERE EXISTS (SELECT 1 FROM accounts a4 WHERE a4.id = o.account_id);

        SELECT
            o.id,
            CASE
                WHEN o.flag THEN (SELECT a1.short_name FROM accounts a1 WHERE a1.id = o.account_id)
                ELSE (SELECT a2.display_name FROM accounts a2 WHERE a2.id = o.account_id)
            END
        FROM orders o;

        SELECT o.id, a1.name, a2.tier
        FROM orders o
        LEFT JOIN accounts a1 ON a1.id = gen_random_uuid()
        LEFT JOIN accounts a2 ON a2.id = gen_random_uuid();
