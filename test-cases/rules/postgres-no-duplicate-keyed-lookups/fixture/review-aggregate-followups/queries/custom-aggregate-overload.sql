CREATE AGGREGATE public.lower(integer) (SFUNC = pg_catalog.int4pl, STYPE = integer, INITCOND = '0');

SELECT (SELECT lower(i.id)
             + (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
             + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
        FROM orders i WHERE FALSE)
FROM orders o;

SELECT (SELECT pg_catalog.lower(i.id::text)::integer
             + (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
             + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
        FROM orders i WHERE FALSE)
FROM orders o;
