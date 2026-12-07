CREATE TABLE public.update_target (id integer);
CREATE TABLE public.update_source (id integer);

CREATE FUNCTION public.update_with_cte() RETURNS void
LANGUAGE sql
BEGIN ATOMIC
  WITH update_target AS (SELECT 1),
       update_source AS (SELECT 2 AS id)
  UPDATE update_target SET id = update_source.id FROM update_source;
END;

DROP TABLE public.update_source CASCADE;
