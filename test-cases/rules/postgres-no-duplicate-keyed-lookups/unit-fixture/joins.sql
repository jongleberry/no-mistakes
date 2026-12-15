SELECT o.id, a1.display_name, a2.tier
        FROM orders o
        LEFT JOIN accounts a1 ON a1.id = o.account_id
        LEFT JOIN accounts a2 ON o.account_id = a2.id
