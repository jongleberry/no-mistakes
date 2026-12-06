CREATE TABLE public.parser_shape (zeta integer, alpha integer);
COMMENT ON COLUMN public.parser_shape.zeta IS 'Order marker';
CREATE VIEW public.parser_mixed AS
    SELECT parser_shape.*, 42 AS marker FROM public.parser_shape;
CREATE VIEW public.parser_derived AS
    SELECT d.* FROM (SELECT zeta FROM public.parser_shape) AS d;
CREATE VIEW public.parser_cte AS
    WITH source AS (SELECT zeta FROM public.parser_shape) SELECT * FROM source;
CREATE VIEW public.parser_union AS
    SELECT zeta, alpha FROM public.parser_shape UNION ALL SELECT * FROM public.parser_shape;
CREATE VIEW public.parser_aliased_union (external_name) AS
    SELECT zeta FROM public.parser_shape UNION ALL SELECT alpha FROM public.parser_shape;
CREATE VIEW public.parser_nested AS
    SELECT zeta FROM public.parser_shape WHERE EXISTS (SELECT * FROM public.parser_shape);
CREATE VIEW public.parser_expression ("External Name") AS
    SELECT 1 + 2 AS internal_name;
CREATE MATERIALIZED VIEW public.parser_materialized AS
    SELECT zeta FROM public.parser_shape WITH DATA;
COMMENT ON MATERIALIZED VIEW public.parser_materialized IS 'Materialized shape';
CREATE MATERIALIZED VIEW IF NOT EXISTS public.parser_materialized AS SELECT 0 AS replacement;
ALTER MATERIALIZED VIEW public.parser_materialized RENAME TO parser_materialized_final;
ALTER VIEW IF EXISTS public.parser_absent RENAME TO parser_absent_final;
ALTER TABLE public.parser_shape ADD COLUMN beta integer;
