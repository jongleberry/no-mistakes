DELETE FROM public.expired AS e USING public.cutoffs AS c
WHERE e.id = c.id RETURNING e.*, row_to_json(c.*);
INSERT INTO public.received AS r (id) VALUES (1) RETURNING row_to_json(r.*);
MERGE INTO public.received AS r USING public.incoming AS i ON r.id = i.id
WHEN MATCHED THEN UPDATE SET payload = i.payload;
SELECT d.*, w.*, u.* FROM (SELECT id FROM base_rows) AS d
JOIN LATERAL app.make_rows(d.id) AS w ON true
CROSS JOIN UNNEST(ARRAY[1, 2]) AS u;
SELECT app.project_row(source_row => r.*) FROM public.source_rows AS r;
WITH table_marker AS (SELECT 1) TABLE public.table_reads;
WITH table_shadow AS (SELECT id FROM public.table_origin) TABLE table_shadow;
SELECT ROW(42)::app.item, DATE '2026-01-01';
