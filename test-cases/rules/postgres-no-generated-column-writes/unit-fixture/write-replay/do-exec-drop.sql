SET search_path TO public;
DO $$ BEGIN
  EXECUTE 'CREATE TEMP TABLE items (id int) ON COMMIT DROP';
  DROP TABLE items;
END $$;
UPDATE public.items SET g = 1;
