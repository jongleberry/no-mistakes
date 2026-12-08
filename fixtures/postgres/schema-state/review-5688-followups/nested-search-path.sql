CREATE TABLE public.existing_tbl (
  id integer PRIMARY KEY
);

SELECT COALESCE(pg_catalog.set_config('search_path', 'tenant_a', false), '');
CREATE TABLE shadowed_after_coalesce (
  id integer PRIMARY KEY
);

SET search_path = public;
CREATE TABLE public.after_restore (
  id integer PRIMARY KEY
);

SELECT 1 WHERE set_config('search_path', 'tenant_b', false) IS NOT NULL;
CREATE TABLE shadowed_after_where (
  id integer PRIMARY KEY
);

SET search_path = public;
WITH change_path AS (
  SELECT pg_catalog.set_config('search_path', 'tenant_c', false)
)
SELECT * FROM change_path;
CREATE TABLE shadowed_after_cte (
  id integer PRIMARY KEY
);
