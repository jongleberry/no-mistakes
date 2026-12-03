CREATE TABLE public.distinct_alias_source (a integer, b integer, c integer);
CREATE VIEW public.distinct_alias_view AS
SELECT DISTINCT ON (b, (a + 1)) a AS b, c FROM public.distinct_alias_source;
ALTER TABLE public.distinct_alias_source DROP COLUMN b CASCADE;

CREATE TYPE public.int4range AS ENUM ('shadow');
CREATE VIEW public.implicit_builtin_range AS SELECT '[1,2)'::int4range AS value;
CREATE VIEW public.explicit_shadow_range AS SELECT 'shadow'::public.int4range AS value;
SET search_path TO public, pg_catalog;
CREATE VIEW public.path_shadow_range AS SELECT 'shadow'::int4range AS value;
DROP TYPE public.int4range CASCADE;

CREATE TABLE public.explicit_regclass_relation (id integer);
CREATE VIEW public.explicit_regclass_reference AS SELECT 'public.explicit_regclass_relation'::pg_catalog.regclass AS value;
CREATE VIEW public.plain_relation_text AS SELECT 'public.explicit_regclass_relation'::text AS value;
DROP TABLE public.explicit_regclass_relation CASCADE;
