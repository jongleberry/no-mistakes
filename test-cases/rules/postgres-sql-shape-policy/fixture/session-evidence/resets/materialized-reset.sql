SELECT COUNT(active) FROM items;
DROP MATERIALIZED VIEW public.items;
SELECT COUNT(active) FROM items;
SET search_path TO middle;
DROP TABLE items;
RESET search_path;
SELECT COUNT(active) FROM items;
