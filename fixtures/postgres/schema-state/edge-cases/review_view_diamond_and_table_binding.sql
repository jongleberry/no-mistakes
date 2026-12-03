CREATE TABLE public.closure_input (key integer PRIMARY KEY);
CREATE TABLE public.table_sort_anchor (key integer PRIMARY KEY);
CREATE VIEW public.qualified_table_with_subquery AS
TABLE public.closure_input ORDER BY (SELECT pg_catalog.max(key) FROM table_sort_anchor);
CREATE VIEW public.closure_left AS SELECT key FROM public.closure_input;
CREATE VIEW public.closure_right AS SELECT key FROM public.closure_input;
CREATE VIEW public.closure_shared AS
SELECT a.key FROM public.closure_left AS a JOIN public.closure_right AS b USING (key);
