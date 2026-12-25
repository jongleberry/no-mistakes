SELECT h.status, count(*)
FROM (SELECT o.status FROM orders o WHERE o.status = $1) h
GROUP BY h.status;

SELECT h.status, count(*)
FROM (SELECT o.status FROM orders o WHERE o.status = $1) h
GROUP BY status;
