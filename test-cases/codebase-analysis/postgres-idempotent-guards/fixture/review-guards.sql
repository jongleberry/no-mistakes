CREATE SCHEMA archive;
CREATE TABLE public.pg_class (relname name, relnamespace oid);
INSERT INTO public.pg_class VALUES ('guarded', 'public'::regnamespace);
SET search_path TO public, pg_catalog;
CREATE TABLE public.native_guarded (id integer PRIMARY KEY);
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_class
    WHERE relname = 'guarded' AND relnamespace = 'public'::regnamespace) THEN
    CREATE TABLE public.guarded (id integer PRIMARY KEY);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_class
    WHERE relname = 'native_guarded' AND relnamespace = 'public'::regnamespace) THEN
    CREATE TABLE IF NOT EXISTS public.native_guarded (other text);
  END IF;
END $$;
CREATE TABLE IF NOT EXISTS public.guarded (actual text);

CREATE TEMP TABLE pg_indexes (schemaname name, tablename name, indexname name);
CREATE TABLE public.index_target (id integer);
CREATE TABLE public.index_child () INHERITS (public.index_target);
CREATE TABLE public.partitioned_index_target (id integer) PARTITION BY RANGE (id);
CREATE TABLE public.index_partition PARTITION OF public.partitioned_index_target FOR VALUES FROM (0) TO (100);
CREATE TABLE public.native_index_target (id integer);
CREATE INDEX native_index ON public.native_index_target (id);
INSERT INTO pg_temp.pg_indexes VALUES
  ('public', 'index_target', 'guarded_index'),
  ('public', 'partitioned_index_target', 'guarded_partition_index');
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_indexes
    WHERE schemaname = 'public' AND tablename = 'index_target' AND indexname = 'guarded_index') THEN
    CREATE UNIQUE INDEX guarded_index ON public.index_target (id);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_indexes
    WHERE schemaname = 'public' AND tablename = 'partitioned_index_target' AND indexname = 'guarded_partition_index') THEN
    CREATE INDEX guarded_partition_index ON public.partitioned_index_target (id);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_indexes
    WHERE schemaname = 'public' AND tablename = 'native_index_target' AND indexname = 'native_index') THEN
    CREATE UNIQUE INDEX IF NOT EXISTS native_index ON public.native_index_target (id);
  END IF;
END $$;

CREATE TABLE public.required (id integer NOT NULL);
ALTER TABLE public.required RENAME CONSTRAINT required_id_not_null TO renamed_required;
CREATE DOMAIN public.positive_id AS integer CONSTRAINT shared_check CHECK (VALUE > 0);
CREATE TABLE public.domain_guard (id integer);
CREATE TABLE public.trigger_guard (id integer);
CREATE TABLE public.ordinary_trigger_guard (id integer);
CREATE FUNCTION public.protect_row() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END $$;
CREATE CONSTRAINT TRIGGER custom_trigger AFTER INSERT ON public.trigger_guard
  FOR EACH ROW EXECUTE FUNCTION public.protect_row();
CREATE TRIGGER ordinary_trigger AFTER INSERT ON public.ordinary_trigger_guard
  FOR EACH ROW EXECUTE FUNCTION public.protect_row();

DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'renamed_required' AND conrelid = 'public.required'::regclass) THEN
    ALTER TABLE public.required ADD CONSTRAINT renamed_required UNIQUE (id);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint WHERE conname = 'shared_check') THEN
    ALTER TABLE public.domain_guard ADD CONSTRAINT shared_check UNIQUE (id);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'custom_trigger' AND conrelid = 'public.trigger_guard'::regclass) THEN
    ALTER TABLE public.trigger_guard ADD CONSTRAINT custom_trigger UNIQUE (id);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'ordinary_trigger' AND conrelid = 'public.ordinary_trigger_guard'::regclass) THEN
    ALTER TABLE public.ordinary_trigger_guard ADD CONSTRAINT ordinary_trigger UNIQUE (id);
  END IF;
END $$;

CREATE TABLE public.parent (id integer);
CREATE TABLE public.child () INHERITS (public.parent);
CREATE TABLE public.only_parent (id integer);
CREATE TABLE public.only_child () INHERITS (public.only_parent);
CREATE TABLE archive.parent (id integer);
CREATE TABLE archive.only_parent (id integer);
SELECT pg_catalog.set_config('search_path', 'arch' || 'ive,public', false);
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'shared' AND conrelid = 'parent'::regclass) THEN
    ALTER TABLE public.parent ADD CONSTRAINT shared CHECK (id > 0);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'local_check' AND conrelid = 'only_parent'::regclass) THEN
    ALTER TABLE ONLY public.only_parent ADD CONSTRAINT local_check CHECK (id > 0) NO INHERIT;
  END IF;
END $$;
SET search_path TO public;
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'shared' AND conrelid = 'public.child'::regclass) THEN
    ALTER TABLE public.child ADD CONSTRAINT shared UNIQUE (id);
  END IF;
END $$;

DROP TABLE IF EXISTS public.restored;
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint WHERE conname = 'obsolete_key') THEN
    ALTER TABLE IF EXISTS public.restored ADD CONSTRAINT obsolete_key UNIQUE (id);
  END IF;
END $$;
CREATE TABLE public.restored (id integer PRIMARY KEY);

SET search_path TO public, pg_catalog;
CREATE TABLE public.recreation_parent (id integer PRIMARY KEY);
CREATE TABLE public.recreation_child (id integer);
CREATE TABLE public.recreation_index_owner (id integer);
CREATE INDEX recreation_index ON public.recreation_index_owner (id);
CREATE TABLE public.recreation_index_target (id integer);
CREATE TABLE public.qualified_recreation_target (id integer);
DO $$ BEGIN
  IF current_setting('migration.drop_recreation_inputs', true) = 'on' THEN
    DROP TABLE public.recreation_child;
    DROP TABLE public.recreation_index_owner;
  END IF;
END $$;
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_class
      WHERE relname = 'recreation_child' AND relnamespace = 'public'::regnamespace) THEN
    CREATE TABLE IF NOT EXISTS public.recreation_child () INHERITS (public.recreation_parent);
  END IF;
END $$;
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_indexes
      WHERE indexname = 'recreation_index' AND tablename = 'recreation_index_target'
        AND schemaname = 'public') THEN
    CREATE UNIQUE INDEX IF NOT EXISTS recreation_index ON public.recreation_index_target (id);
  END IF;
END $$;
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_indexes
      WHERE indexname = 'recreation_index' AND tablename = 'qualified_recreation_target'
        AND schemaname = 'public') THEN
    CREATE UNIQUE INDEX IF NOT EXISTS recreation_index ON public.qualified_recreation_target (id);
  END IF;
END $$;

CREATE TABLE public.proven_index_owner (id integer);
CREATE TABLE public.proven_index_target (id integer);
DO $$ BEGIN
  IF current_setting('migration.add_optional_index', true) = 'on' THEN
    CREATE INDEX optional_lookup ON public.proven_index_owner (id);
  END IF;
END $$;
CREATE INDEX definite_lookup ON public.proven_index_owner (id);
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_indexes
    WHERE indexname = 'definite_lookup' AND tablename = 'proven_index_target' AND schemaname = 'public') THEN
    CREATE INDEX IF NOT EXISTS definite_lookup ON public.proven_index_target (id);
  END IF;
END $$;
