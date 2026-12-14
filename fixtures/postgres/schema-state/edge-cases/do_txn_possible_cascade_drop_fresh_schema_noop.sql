CREATE TABLE public.history (id integer PRIMARY KEY);

DO $$
BEGIN
  IF current_setting('app.alter', true) = 'yes' THEN
    ALTER TABLE public.history ADD COLUMN extra text;
  END IF;
END;
$$;

CREATE SCHEMA scratch;
CREATE TABLE public.accounts (id integer PRIMARY KEY);

DO $$
BEGIN
  DROP TABLE IF EXISTS scratch.old CASCADE;
  IF current_setting('app.rollback', true) = 'yes' THEN
    ROLLBACK;
  END IF;
END;
$$;
