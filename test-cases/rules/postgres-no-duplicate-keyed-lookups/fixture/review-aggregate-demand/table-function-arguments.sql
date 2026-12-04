SELECT max((SELECT k FROM reference_value(o.*) AS r(k))) FROM orders o;
SELECT max((SELECT r.k
            FROM orders o CROSS JOIN LATERAL reference_value(o.*) r(k)
            LIMIT 1))
FROM orders o;
SELECT percentile_disc(0.5) WITHIN GROUP (ORDER BY to_jsonb(o.*)::text) FROM orders o;
SELECT max(1) FILTER (WHERE to_jsonb(o.*) IS NOT NULL) FROM orders o;
SELECT count(o.*) FROM orders o;
SELECT (SELECT jsonb_object_agg(p.id, o.*) FROM orders p) FROM orders o;
