DO $$
BEGIN
  IF current_setting('app.mode', true) = 'legacy' THEN
    CREATE TABLE public.accounts (legacy_id integer);
  END IF;
END
$$;

CREATE TABLE IF NOT EXISTS public.accounts (
  id integer PRIMARY KEY,
  email text UNIQUE
);

DROP TABLE IF EXISTS public.recreated;
CREATE TABLE IF NOT EXISTS public.recreated (
  id integer PRIMARY KEY
);
