CREATE TABLE public.direct_old (id integer);
CREATE TABLE public.executed_old (id integer);
CREATE TABLE public.readers (id integer);
CREATE TABLE public.items (id integer PRIMARY KEY);

DO $$
BEGIN
  DROP TABLE public.direct_old CASCADE;
  IF current_setting('app.stop_migration', true) = 'yes' THEN
    RAISE EXCEPTION 'migration stopped';
  END IF;
END
$$;

DO $$
BEGIN
  EXECUTE 'DROP TABLE public.executed_old CASCADE';
  IF current_setting('app.stop_migration', true) = 'yes' THEN
    RAISE EXCEPTION 'migration stopped';
  END IF;
END
$$;
