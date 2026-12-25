SELECT status, count(*)
FROM orders
WHERE status = $1
GROUP BY status;

SELECT h.state, count(*)
FROM (SELECT status AS state FROM orders WHERE status = $1) h
GROUP BY h.state;
