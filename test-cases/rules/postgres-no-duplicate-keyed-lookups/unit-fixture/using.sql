SELECT o.id, a1.name, a2.tier
        FROM orders o
        LEFT JOIN accounts a1 USING (account_id)
        LEFT JOIN accounts a2 ON a2.account_id = o.account_id
