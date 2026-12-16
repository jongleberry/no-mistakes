DROP TABLE public.items;
CREATE VIEW staging AS SELECT 1 AS active;
ALTER TABLE staging RENAME TO items;
SELECT COUNT(active) FROM public.items;
