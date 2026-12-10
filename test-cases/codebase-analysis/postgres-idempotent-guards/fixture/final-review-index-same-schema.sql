SET migration.reserve_lookup TO 'on';
CREATE TABLE public.alpha (id integer);
CREATE TABLE public.zeta (id integer);
DO $$ BEGIN
  IF current_setting('migration.reserve_lookup', true) = 'on' THEN
    CREATE TABLE public.alpha_id_idx (id integer);
  END IF;
END $$;
CREATE INDEX ON public.alpha (id);
DO $$ BEGIN
  IF current_setting('migration.reserve_lookup', true) = 'on' THEN
    DROP TABLE public.alpha_id_idx;
  END IF;
END $$;
CREATE UNIQUE INDEX alpha_id_idx ON public.zeta (id);
DROP INDEX alpha_id_idx;
