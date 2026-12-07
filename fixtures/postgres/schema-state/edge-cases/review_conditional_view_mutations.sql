CREATE TABLE public.former_source (id integer);
CREATE VIEW public.maybe_replaced AS SELECT id FROM public.former_source;
CREATE VIEW public.maybe_dropped AS SELECT 1 AS id;
CREATE VIEW public.maybe_dropped_child AS SELECT id FROM public.maybe_dropped;
CREATE VIEW public.retained_view AS SELECT 2 AS id;
DO $$
BEGIN
    IF current_setting('application_name') = 'mutate_views' THEN
        EXECUTE 'CREATE OR REPLACE VIEW public.maybe_replaced AS SELECT 3 AS id';
        EXECUTE 'DROP VIEW public.maybe_dropped CASCADE';
    END IF;
END $$;
DROP TABLE public.former_source CASCADE;
