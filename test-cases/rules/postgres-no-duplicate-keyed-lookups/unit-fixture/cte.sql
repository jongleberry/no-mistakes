
        WITH enriched AS (
            SELECT
                o.id,
                (SELECT a1.name FROM accounts a1 WHERE a1.id = o.account_id) AS n,
                (SELECT a2.tier FROM accounts a2 WHERE a2.id = o.account_id) AS t
            FROM orders o
        )
        SELECT id FROM enriched;

        UPDATE orders o
        SET
            cached_name = (SELECT a1.name FROM accounts a1 WHERE a1.id = o.account_id),
            cached_tier = (SELECT a2.tier FROM accounts a2 WHERE a2.id = o.account_id);

        DELETE FROM orders o
        WHERE (SELECT a1.active FROM accounts a1 WHERE a1.id = o.account_id)
          AND (SELECT a2.locked FROM accounts a2 WHERE a2.id = o.account_id);
