WITH unused_cte AS (
    SELECT pg_catalog.set_config('search_path', 'other', false)
)
SELECT 1;

CREATE TABLE after_unused_cte (id integer PRIMARY KEY);

SELECT coalesce(pg_catalog.set_config('search_path', 'other', false), '')
WHERE false;

SELECT (SELECT count(*) FROM pg_class), row_number() OVER (), pg_catalog.set_config('search_path', 'other', false)
WHERE false;

CREATE TABLE after_where_false_nested (id integer PRIMARY KEY);

SELECT count(*), pg_catalog.set_config('search_path', 'other', false)
WHERE false;

CREATE TABLE after_where_false_agg (id integer PRIMARY KEY);

SET search_path TO public;

SELECT count(1) FILTER (WHERE true), pg_catalog.set_config('search_path', 'other', false)
WHERE false;

CREATE TABLE after_where_false_filter_agg (id integer PRIMARY KEY);

SET search_path TO public;

SELECT custom.my_agg(1), pg_catalog.set_config('search_path', 'other', false)
WHERE false;

CREATE TABLE after_where_false_custom_agg (id integer PRIMARY KEY);

SET search_path TO public;

SELECT abs('x'::text), pg_catalog.set_config('search_path', 'other', false)
WHERE false;

CREATE TABLE after_where_false_unqualified_call (id integer PRIMARY KEY);
