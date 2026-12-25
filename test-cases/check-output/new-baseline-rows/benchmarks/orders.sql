SELECT count(*) FROM orders;
SELECT 1; EXPLAIN (ANALYZE $1) UPDATE orders SET status = 'paid' WHERE id = 1;
