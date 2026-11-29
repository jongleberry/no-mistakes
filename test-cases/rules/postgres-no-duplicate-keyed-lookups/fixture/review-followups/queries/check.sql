SELECT a.name, b.tier
FROM orders o
LEFT JOIN accounts a ON a.id = o.account_id
LEFT JOIN accounts b ON b.id = o.account_id
FETCH FIRST 0 ROWS ONLY;

WITH unused AS (
    SELECT o.id
    FROM orders o
    LEFT JOIN accounts a ON a.id = o.account_id
    LEFT JOIN accounts b ON b.id = o.account_id
)
SELECT * FROM unused FETCH FIRST 0 ROWS ONLY;

SELECT a.name, b.tier
FROM orders o
LEFT JOIN accounts a ON a.id = o.account_id
LEFT JOIN accounts b ON b.id = o.account_id
FETCH FIRST 1 ROW ONLY;

SELECT CASE
    WHEN o.enabled OR o.visible THEN NULL
    ELSE CASE WHEN o.enabled THEN
        (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
        + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
    END
END
FROM orders o;

SELECT CASE
    WHEN o.enabled OR o.visible THEN NULL
    ELSE CASE WHEN o.enabled IS NOT TRUE THEN
        (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
        + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
    END
END
FROM orders o;

SELECT CASE WHEN FALSE THEN pg_catalog.stddev_pop(
    (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
    + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
) ELSE 0 END
FROM orders o;

SELECT CASE WHEN FALSE THEN pg_catalog.var_pop(
    (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
    + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
) ELSE 0 END
FROM orders o;

WITH RECURSIVE unused AS (
    SELECT o.id
    FROM orders o
    LEFT JOIN accounts a ON a.id = o.account_id
    LEFT JOIN accounts b ON b.id = o.account_id
)
SELECT 1;

WITH RECURSIVE used AS (
    SELECT o.id
    FROM orders o
    LEFT JOIN accounts a ON a.id = o.account_id
    LEFT JOIN accounts b ON b.id = o.account_id
)
SELECT id FROM used;

MERGE INTO orders o
USING (SELECT 1 AS id FETCH FIRST 0 ROWS ONLY) s
ON o.id = s.id
WHEN MATCHED THEN UPDATE SET total =
    (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
    + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
WHEN NOT MATCHED BY TARGET THEN INSERT (id, total) VALUES (
    s.id,
    (SELECT a.n FROM accounts a WHERE a.id = s.id)
    + (SELECT b.n FROM accounts b WHERE b.id = s.id)
)
WHEN NOT MATCHED BY SOURCE THEN UPDATE SET total =
    (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
    + (SELECT b.n FROM accounts b WHERE b.id = o.account_id);

SELECT CASE NULL::boolean WHEN o.enabled IS NULL THEN
    (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
    + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
    ELSE 0 END
FROM orders o;

SELECT pg_catalog.first_value(
    (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
    + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
) OVER (ORDER BY o.id ROWS BETWEEN 1 PRECEDING AND 2 PRECEDING)
FROM orders o;

SELECT pg_catalog.nth_value(
    (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
    + (SELECT b.n FROM accounts b WHERE b.id = o.account_id),
    (SELECT c.n FROM accounts c WHERE c.id = o.account_id)
    + (SELECT d.n FROM accounts d WHERE d.id = o.account_id)
) OVER (ORDER BY o.id ROWS BETWEEN 1 PRECEDING AND 2 PRECEDING)
FROM orders o;

WITH unused AS (
    SELECT o.id
    FROM orders o
    LEFT JOIN accounts a ON a.id = o.account_id
    LEFT JOIN accounts b ON b.id = o.account_id
)
SELECT EXISTS (SELECT (SELECT id FROM unused));

WITH unused AS (
    SELECT o.id
    FROM orders o
    LEFT JOIN accounts a ON a.id = o.account_id
    LEFT JOIN accounts b ON b.id = o.account_id
)
VALUES (1), ((SELECT id FROM unused)) LIMIT 1;

WITH used AS (
    SELECT o.id
    FROM orders o
    LEFT JOIN accounts a ON a.id = o.account_id
    LEFT JOIN accounts b ON b.id = o.account_id
)
VALUES ((SELECT id FROM used)), (1) LIMIT 1;

SELECT pg_catalog.ntile(2) OVER (
    ORDER BY o.id ROWS BETWEEN
    ((SELECT a.n FROM accounts a WHERE a.id = o.account_id)
      + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)) PRECEDING
    AND CURRENT ROW
)
FROM orders o;

SELECT CASE WHEN pg_catalog.bool_or(o.enabled) THEN 0 ELSE pg_catalog.stddev_pop(
    (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
    + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
) END
FROM orders o;

SELECT CASE WHEN pg_catalog.bool_or(o.enabled) THEN 0 ELSE pg_catalog.var_pop(
    (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
    + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
) END
FROM orders o;

SELECT x.result
FROM orders o INNER JOIN flags f ON f.order_id = o.id AND o.enabled
CROSS JOIN XMLTABLE('/rows/row' PASSING '<rows><row/></rows>'::xml
    COLUMNS result integer DEFAULT CASE WHEN o.enabled IS NOT TRUE THEN
        (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
        + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
    END
) AS x;

SELECT CASE WHEN o.enabled THEN (
    SELECT (SELECT a.n FROM accounts a WHERE a.id = x.account_id)
           + (SELECT b.n FROM accounts b WHERE b.id = x.account_id)
    FROM related x WHERE o.enabled IS FALSE
) END
FROM orders o;

SELECT CASE WHEN o.enabled THEN (
    SELECT (SELECT a.n FROM accounts a WHERE a.id = x.account_id)
           + (SELECT b.n FROM accounts b WHERE b.id = x.account_id)
    FROM related x WHERE o.enabled IS TRUE
) END
FROM orders o;

SELECT CASE WHEN o.enabled IS FALSE THEN
    (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
    + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
END
FROM orders o GROUP BY o.enabled, o.account_id HAVING o.enabled;

SELECT pg_catalog.sum(CASE WHEN o.enabled IS FALSE THEN
    (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
    + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
    ELSE 0 END)
FROM orders o GROUP BY o.enabled HAVING o.enabled;

SELECT o.*, (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
FROM (VALUES (1, 2)) AS o(id, account_id)
GROUP BY o.id, o.account_id, 3
HAVING (SELECT a.n FROM accounts a WHERE a.id = o.account_id) > 0;

SELECT (SELECT pg_catalog.count(o.*)) +
       (SELECT a.n FROM accounts a WHERE a.id = $1) +
       (SELECT b.n FROM accounts b WHERE b.id = $1)
FROM orders o WHERE false;

SELECT (SELECT pg_catalog.count(t.*) FROM orders t) +
       (SELECT a.n FROM accounts a WHERE a.id = $1) +
       (SELECT b.n FROM accounts b WHERE b.id = $1)
FROM orders o WHERE false;

SELECT CASE WHEN o.enabled THEN 0 ELSE pg_catalog.sum((
    SELECT (SELECT a.n FROM accounts a WHERE a.id = x.account_id)
           + (SELECT b.n FROM accounts b WHERE b.id = x.account_id)
    FROM related x WHERE x.order_id = o.id
)) OVER () END
FROM orders o WHERE o.enabled;

SELECT CASE WHEN true THEN 0 ELSE pg_catalog.sum((
    SELECT (SELECT a.n FROM accounts a WHERE a.id = x.account_id)
           + (SELECT b.n FROM accounts b WHERE b.id = x.account_id)
    FROM related x WHERE x.order_id = o.id
)) OVER () END
FROM orders o WHERE o.enabled;

MERGE INTO orders o USING incoming s ON o.id = s.id
WHEN MATCHED THEN UPDATE SET total = s.total
RETURNING (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
        + (SELECT b.n FROM accounts b WHERE b.id = new.account_id);

MERGE INTO orders o USING incoming s ON o.id = s.id
WHEN NOT MATCHED BY SOURCE THEN DELETE
RETURNING CASE WHEN s.id IS NOT NULL THEN
    (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
    + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
END;

MERGE INTO orders o USING incoming s ON o.id = s.id
WHEN NOT MATCHED BY SOURCE THEN DELETE
RETURNING CASE WHEN s.id IS NULL THEN
    (SELECT a.n FROM accounts a WHERE a.id = old.account_id)
    + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
END;

SELECT CASE WHEN pg_catalog.bool_or(o.enabled) THEN 0
WHEN pg_catalog.sum((
    SELECT (SELECT a.n FROM accounts a WHERE a.id = x.account_id)
           + (SELECT b.n FROM accounts b WHERE b.id = x.account_id)
    FROM related x WHERE x.order_id = o.id
)) > 0 THEN 1 ELSE 0 END
FROM orders o;

DELETE FROM orders o
RETURNING CASE WHEN new.id IS NOT NULL THEN
    (SELECT a.n FROM accounts a WHERE a.id = new.account_id)
    + (SELECT b.n FROM accounts b WHERE b.id = new.account_id)
END;

SELECT o.*,
       (SELECT a.n FROM accounts a WHERE a.id = o.account_id),
       (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
FROM orders o
GROUP BY 1;

SELECT (SELECT pg_catalog.count(unnest.*) FROM unnest(ARRAY[1])) +
       (SELECT a.n FROM accounts a WHERE a.id = $1) +
       (SELECT b.n FROM accounts b WHERE b.id = $1)
FROM orders o WHERE false;

SELECT (
    SELECT (SELECT a.n FROM accounts a WHERE a.id = i.account_id)
           + (SELECT b.n FROM accounts b WHERE b.id = i.account_id)
    FROM orders i
    GROUP BY i.enabled, i.account_id HAVING NOT i.enabled
    LIMIT 1
)
FROM orders o GROUP BY o.enabled HAVING o.enabled;

SELECT
    (SELECT a.n::text FROM accounts a WHERE a.id = o.account_id ORDER BY a.n LIMIT 1),
    (SELECT b.n::text FROM accounts b WHERE b.id = o.account_id ORDER BY n LIMIT 1)
FROM orders o;

SELECT
    (SELECT pg_catalog.count(j.*)
     FROM accounts a JOIN accounts b USING (id) AS j),
    (SELECT x.id FROM accounts x WHERE x.id = 1),
    (SELECT y.id FROM accounts y WHERE y.id = 1)
WHERE false;

SELECT pg_catalog.first_value((
  SELECT pg_catalog.sum(o.id) FILTER (
    WHERE (SELECT a.id FROM accounts a WHERE a.id = o.account_id)
      = (SELECT b.id FROM accounts b WHERE b.id = o.account_id)
  )
)) OVER (ROWS BETWEEN 2 FOLLOWING AND 1 FOLLOWING)
FROM orders o;

SELECT pg_catalog.first_value((
  SELECT pg_catalog.sum(i.id) FILTER (
    WHERE (SELECT a.id FROM accounts a WHERE a.id = o.account_id)
      = (SELECT b.id FROM accounts b WHERE b.id = o.account_id)
  )
  FROM orders i
)) OVER (ROWS BETWEEN 2 FOLLOWING AND 1 FOLLOWING)
FROM orders o;

SELECT
  (SELECT 1 FROM accounts z ORDER BY count(z.*)),
  a.name, b.tier
FROM orders o
LEFT JOIN accounts a ON a.id = o.account_id
LEFT JOIN accounts b ON b.id = o.account_id
WHERE false;

SELECT sum(CASE WHEN o.enabled IS FALSE THEN
    (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
    + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
    ELSE 0 END)
FROM orders o GROUP BY o.enabled HAVING o.enabled IS TRUE;

SELECT
   (SELECT count(xmltable.*)
    FROM XMLTABLE('/r' PASSING ('<r/>'::xml)
                  COLUMNS n integer PATH '1')),
   (SELECT count(json_table.*)
    FROM JSON_TABLE('[1]'::jsonb, '$[*]' COLUMNS (n integer PATH '$'))),
   a.name, b.tier
FROM orders o
LEFT JOIN accounts a ON a.id = o.account_id
LEFT JOIN accounts b ON b.id = o.account_id
WHERE false;

SELECT pg_catalog.first_value((
  SELECT pg_catalog.percentile_cont(o.p)
  WITHIN GROUP (ORDER BY (
    (SELECT a.id FROM accounts a WHERE a.id = $1) +
    (SELECT b.id FROM accounts b WHERE b.id = $1)
  ))
)) OVER (ROWS BETWEEN 2 FOLLOWING AND 1 FOLLOWING)
FROM (VALUES (0.5::double precision)) AS o(p);

SELECT COALESCE(
  o.v,
  pg_catalog.lag((
    SELECT CASE WHEN o.v IS NOT NULL THEN
      (SELECT a.id FROM accounts a WHERE a.id = $1)
      + (SELECT b.id FROM accounts b WHERE b.id = $1)
    END
  )) OVER (ORDER BY o.n)
)
FROM (VALUES (1, 1), (2, NULL::integer)) AS o(n, v);

SELECT COALESCE(
  o.v,
  (
    SELECT CASE WHEN o.v IS NOT NULL THEN
      (SELECT a.id FROM accounts a WHERE a.id = $1)
      + (SELECT b.id FROM accounts b WHERE b.id = $1)
    END
  )
)
FROM (VALUES (1, 1), (2, NULL::integer)) AS o(n, v);

SELECT
   (SELECT count(public.accounts.*) FROM postgres.public.accounts),
   a.id, b.id
FROM accounts o
LEFT JOIN accounts a ON a.id = o.id
LEFT JOIN accounts b ON b.id = o.id
WHERE false;

SELECT pg_catalog.stddev_samp(CASE WHEN o.enabled IS FALSE THEN
    (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
    + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
    ELSE 0 END)
FROM orders o
GROUP BY ROLLUP(o.enabled, o.account_id)
HAVING o.enabled IS TRUE;

SELECT pg_catalog.abs(CASE WHEN o.enabled IS FALSE THEN
    (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
    + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
    ELSE 0 END)
FROM orders o
GROUP BY ROLLUP(o.enabled, o.account_id)
HAVING o.enabled IS TRUE;

SELECT (SELECT pg_catalog.row_to_json(o.*)), a.name, b.tier
FROM orders o
LEFT JOIN accounts a ON a.id = o.account_id
LEFT JOIN accounts b ON b.id = o.account_id
WHERE false;

SELECT (SELECT pg_catalog.to_jsonb(pg_catalog.count(o.*))), a.name, b.tier
FROM orders o
LEFT JOIN accounts a ON a.id = o.account_id
LEFT JOIN accounts b ON b.id = o.account_id
WHERE false
GROUP BY a.name, b.tier;

SELECT (SELECT count(postgres.public.accounts.*) FROM public.accounts), a.name, b.tier
FROM orders o
LEFT JOIN accounts a ON a.id = o.account_id
LEFT JOIN accounts b ON b.id = o.account_id
WHERE false;

SELECT (SELECT count(public.accounts.*) FROM accounts), a.name, b.tier
FROM orders o
LEFT JOIN accounts a ON a.id = o.account_id
LEFT JOIN accounts b ON b.id = o.account_id
WHERE false;
