CREATE TABLE public.conditional_parent (id integer);
CREATE TABLE public.conditional_child () INHERITS (public.conditional_parent);
CREATE TABLE public.unrelated_alter (id integer);
DO $$
BEGIN
  IF current_setting('app.ddl_enabled', true) = 'on' THEN
    EXECUTE 'ALTER TABLE public.conditional_parent ALTER COLUMN id TYPE bigint';
  END IF;
END
$$;
