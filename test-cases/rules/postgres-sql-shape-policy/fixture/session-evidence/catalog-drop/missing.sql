DROP VIEW IF EXISTS missing.items;
DROP TABLE public.items;
CREATE VIEW items AS SELECT 1 AS active;
SELECT COUNT(active) FROM items;
DROP VIEW public.items;
SELECT COUNT(active) FROM items;
