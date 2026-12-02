SELECT max((SELECT k FROM reference_value(o.*) AS r(k))) FROM orders o;
SELECT max((SELECT r.k
            FROM orders o CROSS JOIN LATERAL reference_value(o.*) r(k)
            LIMIT 1))
FROM orders o;
