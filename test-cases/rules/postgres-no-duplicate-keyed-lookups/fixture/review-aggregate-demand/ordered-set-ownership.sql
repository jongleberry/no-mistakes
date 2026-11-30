SELECT (SELECT pg_catalog.percentile_disc(0.5) WITHIN GROUP (ORDER BY o.id))
FROM orders o
WHERE FALSE;

SELECT (SELECT pg_catalog.percentile_disc(0.5) WITHIN GROUP (ORDER BY 1)
               FILTER (WHERE o.id IS NOT NULL))
FROM orders o
WHERE FALSE;

SELECT (SELECT pg_catalog.percentile_disc(0.5) WITHIN GROUP (ORDER BY 1))
FROM orders o
WHERE FALSE;

SELECT pg_catalog.row_number() OVER ()
FROM orders o
WHERE FALSE;
