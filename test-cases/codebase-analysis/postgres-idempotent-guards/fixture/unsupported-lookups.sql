CREATE TABLE public.books (id integer PRIMARY KEY);
CREATE TABLE public.catalog_copy (conname name);
CREATE TABLE public.readers (id integer PRIMARY KEY);

DO $$ BEGIN
  IF NOT EXISTS (SELECT count(*) FROM pg_constraint WHERE conname = 'aggregate_guard') THEN
    ALTER TABLE public.books ADD CONSTRAINT aggregate_guard CHECK (id >= 0);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'extra_predicate' OR conname = 'readers_pkey') THEN
    ALTER TABLE public.books ADD CONSTRAINT extra_predicate CHECK (id >= 0);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM public.catalog_copy WHERE conname = 'noncatalog_source') THEN
    ALTER TABLE public.books ADD CONSTRAINT noncatalog_source CHECK (id >= 0);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'multiple_alter_actions') THEN
    ALTER TABLE public.books ADD CONSTRAINT multiple_alter_actions CHECK (id >= 0),
      ADD COLUMN title text;
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'compound_guard') AND TRUE THEN
    ALTER TABLE public.books ADD CONSTRAINT compound_guard CHECK (id >= 0);
  END IF;
  IF NOT EXISTS (SELECT 1 WHERE TRUE) THEN
    ALTER TABLE public.books ADD CONSTRAINT no_from CHECK (id >= 0);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_constraint AS c WHERE c.conname = 'aliased_source') THEN
    ALTER TABLE public.books ADD CONSTRAINT aliased_source CHECK (id >= 0);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_constraint JOIN pg_class ON pg_class.oid = pg_constraint.conrelid
    WHERE conname = 'joined_source') THEN
    ALTER TABLE public.books ADD CONSTRAINT joined_source CHECK (id >= 0);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE TRUE) THEN
    ALTER TABLE public.books ADD CONSTRAINT no_identity CHECK (id >= 0);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE lower(conname) = 'computed_column') THEN
    ALTER TABLE public.books ADD CONSTRAINT computed_column CHECK (id >= 0);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = current_setting('application_name')) THEN
    ALTER TABLE public.books ADD CONSTRAINT computed_name CHECK (id >= 0);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'numeric_owner' AND conrelid = 25::regclass) THEN
    ALTER TABLE public.books ADD CONSTRAINT numeric_owner CHECK (id >= 0);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'set_operation' UNION ALL SELECT 1) THEN
    ALTER TABLE public.books ADD CONSTRAINT set_operation CHECK (id >= 0);
  END IF;
END $$;
