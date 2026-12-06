CREATE VIEW public.conditional_view AS SELECT 1 AS id;
CREATE VIEW public.unknown_view AS SELECT 1 AS id;
CREATE VIEW public.unrelated_view AS SELECT 1 AS id;
DO $$
BEGIN
  IF current_setting('app.ddl_enabled', true) = 'on' THEN
    EXECUTE 'ALTER VIEW public.conditional_view RENAME TO conditional_target';
  END IF;
END
$$;
SELECT pg_catalog.set_config('search_path', 'pub' || 'lic', false);
ALTER VIEW unknown_view RENAME TO unknown_target;
