SET search_path TO public;
SET search_path TO audit;
DO $$
DECLARE cmd text := 'CREATE VIEW v AS SELECT 1 AS id, 2 AS g';
BEGIN
  SET search_path TO public;
  EXECUTE cmd;
END $$;
CREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
UPDATE public.v SET g = 1;
