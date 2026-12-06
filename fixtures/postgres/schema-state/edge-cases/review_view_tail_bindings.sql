CREATE TABLE public.view_tail_local (id integer PRIMARY KEY);
CREATE TABLE public.view_tail_qualified (id integer PRIMARY KEY);
CREATE VIEW public.view_tail_mixed_binding AS
SELECT local.id FROM view_tail_local AS local JOIN public.view_tail_qualified AS qualified USING (id);
CREATE VIEW public.view_tail_table_sort AS
TABLE view_tail_order_external ORDER BY (SELECT max(id) FROM view_tail_local);
CREATE VIEW public.view_tail_numeric_regclass AS SELECT '0'::regclass AS object_id;
CREATE VIEW public.view_tail_underscore_type AS
SELECT view_tail_external._independent_enum 'initial' AS value;
COMMENT ON VIEW public.view_tail_externally_commented IS 'managed comment over archived view';
DROP TYPE view_tail_external.outside_unused RESTRICT;
ALTER TYPE view_tail_external.outside_renamed RENAME VALUE 'initial' TO 'renamed';
DROP TYPE IF EXISTS view_tail_external._independent_enum CASCADE;

CREATE TABLE public.coverage_relation_kind_transition (id integer);
DO $$
BEGIN
    IF current_setting('app.ddl_enabled', true) = 'on' THEN
        EXECUTE 'ALTER TABLE public.coverage_relation_kind_transition RENAME TO coverage_kind_old_a';
    ELSE
        EXECUTE 'ALTER TABLE public.coverage_relation_kind_transition RENAME TO coverage_kind_old_b';
    END IF;
END
$$;
CREATE VIEW public.coverage_relation_kind_transition AS SELECT 7 AS value;
COMMENT ON VIEW public.coverage_relation_kind_transition IS 'comment for the view, not the table';
