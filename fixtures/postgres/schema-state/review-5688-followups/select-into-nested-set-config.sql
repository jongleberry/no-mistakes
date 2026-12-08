SELECT coalesce(pg_catalog.set_config('search_path', 'public', false), '') AS setting
INTO public.path_log;

CREATE TABLE later_unqualified (id integer);
