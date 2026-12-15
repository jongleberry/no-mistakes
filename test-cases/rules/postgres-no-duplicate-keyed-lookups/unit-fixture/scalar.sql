SELECT
            o.id,
            (SELECT display_name FROM accounts WHERE id = o.account_id) AS name,
            (SELECT tier FROM accounts WHERE id = o.account_id) AS tier
        FROM orders o
