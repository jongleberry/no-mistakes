CREATE SCHEMA type_path;
CREATE TABLE public.known_table (id integer);

SELECT pg_catalog.set_config('search_path', 'type_' || 'path', false);
CREATE TABLE public.known_builtins (
    magnitude numeric(10,2),
    observed_at timestamp without time zone,
    observed_exactly_at timestamp(3) without time zone,
    wall_clock time(2) without time zone,
    labels character varying(12)[],
    flags bit(8)
);
ALTER TABLE public.known_table ADD COLUMN observed_at timestamp(2) without time zone;
