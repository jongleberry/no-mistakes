DROP TABLE items;
SELECT COUNT(active) FROM items;
CREATE VIEW analyst.items AS SELECT 1 AS active;
SELECT COUNT(active) FROM items;
DISCARD ALL;
SELECT COUNT(active) FROM items;
DROP VIEW analyst.items;
SELECT COUNT(active) FROM items;
