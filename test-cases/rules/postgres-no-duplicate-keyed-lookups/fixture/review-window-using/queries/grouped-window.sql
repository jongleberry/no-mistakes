SELECT pg_catalog.lag(public.total(
    CASE WHEN o.enabled IS FALSE THEN
        (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
        + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
    ELSE 0 END
)) OVER ()
FROM orders o
GROUP BY ROLLUP(o.enabled, o.account_id)
HAVING o.enabled IS TRUE;
