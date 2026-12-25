SELECT h.status, count(*)
FROM (SELECT o.status FROM orders o) h
GROUP BY h.status;

SELECT h.status, count(*)
FROM (SELECT o.status FROM orders o WHERE o.status IN ($1, $2)) h
GROUP BY h.status;

SELECT h.label, count(*)
FROM (SELECT o.status || '' AS label FROM orders o WHERE o.status = $1) h
GROUP BY h.label;
