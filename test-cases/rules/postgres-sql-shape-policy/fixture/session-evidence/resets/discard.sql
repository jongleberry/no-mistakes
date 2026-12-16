CREATE TABLE pg_temp.orders(active integer);
SELECT COUNT(active) FROM orders;
DISCARD ALL;
SELECT COUNT(active) FROM orders;
