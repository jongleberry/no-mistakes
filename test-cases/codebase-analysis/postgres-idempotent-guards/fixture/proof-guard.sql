CREATE TABLE public.control (id integer);
CREATE TABLE public.old (id integer);
DROP TABLE public.old;
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'positive' AND conrelid = 'public.old'::regclass) THEN
    ALTER TABLE IF EXISTS public.old ADD CONSTRAINT positive CHECK (id > 0);
  END IF;
END $$;
