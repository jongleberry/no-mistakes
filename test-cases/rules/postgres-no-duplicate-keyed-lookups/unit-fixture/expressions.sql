
        INSERT INTO report(name, tier)
        VALUES (
            (SELECT name FROM accounts WHERE id = $1),
            (SELECT tier FROM accounts WHERE id = $1)
        );

        SELECT count(*)
        FROM orders o
        GROUP BY
            (SELECT name FROM accounts WHERE id = o.account_id),
            (SELECT tier FROM accounts WHERE id = o.account_id);

        SELECT o.id, a.name, b.tier
        FROM accounts o
        LEFT JOIN accounts a USING (account_id)
        LEFT JOIN accounts b USING (account_id);

        SELECT o.id
        FROM orders o
        LEFT JOIN teams t ON t.id = o.team_id
          AND (SELECT a1.active FROM accounts a1 WHERE a1.id = o.account_id)
          AND (SELECT a2.verified FROM accounts a2 WHERE a2.id = o.account_id);

        SELECT
            o.id,
            CASE
                WHEN o.flag THEN
                    (SELECT a1.short_name FROM accounts a1 WHERE a1.id = o.account_id)
                    || (SELECT a2.tier FROM accounts a2 WHERE a2.id = o.account_id)
                ELSE (SELECT a3.display_name FROM accounts a3 WHERE a3.id = o.account_id)
            END
        FROM orders o;

        MERGE INTO orders o
        USING incoming_orders s ON o.id = s.id
        WHEN MATCHED AND (SELECT a1.active FROM accounts a1 WHERE a1.id = s.account_id) THEN
            UPDATE SET status = 'a'
        WHEN MATCHED AND (SELECT a2.locked FROM accounts a2 WHERE a2.id = s.account_id) THEN
            UPDATE SET status = 'b'
        RETURNING
            (SELECT a3.name FROM accounts a3 WHERE a3.id = s.account_id),
            (SELECT a4.tier FROM accounts a4 WHERE a4.id = s.account_id);

        UPDATE orders o
        SET cached_name = (SELECT a1.name FROM accounts a1 WHERE a1.id = o.account_id)
        RETURNING
            (SELECT a2.name FROM accounts a2 WHERE a2.id = o.account_id),
            (SELECT a3.tier FROM accounts a3 WHERE a3.id = o.account_id);
