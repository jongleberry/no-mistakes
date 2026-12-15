CREATE SCHEMA app;
CREATE TYPE public.mood AS ENUM ('ok');
SET search_path = app, public;
DO $$
BEGIN
  IF random() > 0.5 THEN
    CREATE DOMAIN app.mood AS text;
  END IF;
END
$$;
CREATE TABLE public.t(c mood);
CREATE DOMAIN public.d AS integer;
CREATE TABLE public.generated_values (
  x integer,
  g integer GENERATED ALWAYS AS ((x::public.d)::integer) STORED
);
ALTER TYPE public.d RENAME TO old_d;
CREATE DOMAIN public.d AS integer;
DROP DOMAIN public.d CASCADE;
