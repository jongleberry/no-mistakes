CREATE TABLE public.items (id integer, g integer);
CREATE TABLE audit.items (id integer);
SET search_path TO public;
DO $$
DECLARE cmd text := 'SET search_path TO audit; ALTER TABLE items ADD COLUMN g integer GENERATED ALWAYS AS (id + 1) STORED';
BEGIN
  EXECUTE cmd;
END $$;
UPDATE public.items SET g = 1;
UPDATE audit.items SET g = 1;
