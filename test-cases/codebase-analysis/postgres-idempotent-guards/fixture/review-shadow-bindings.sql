CREATE SCHEMA earlier;
CREATE SCHEMA middle;
CREATE SCHEMA later;
SET search_path TO earlier, middle, later, public;

CREATE TABLE middle.items (id integer, extra integer);
CREATE TABLE later.items (id integer, extra integer);
CREATE TABLE middle.parent (id integer PRIMARY KEY) PARTITION BY LIST (id);
CREATE TABLE middle.child (id integer PRIMARY KEY);
CREATE TABLE middle.second_child (id integer PRIMARY KEY);
CREATE TABLE middle.referencing (id integer REFERENCES middle.parent (id));
CREATE TABLE public.lookup_target (id integer);
CREATE TABLE public.temp_shadow (id integer);
CREATE TABLE middle.inheritance_parent (id integer);
CREATE TABLE middle.inheritance_child (id integer);
CREATE TABLE public.untouched (id integer);

DO $$ BEGIN
  IF current_setting('application_name') = 'shadow' THEN
    CREATE TABLE earlier.items (id integer, extra integer);
    CREATE TABLE earlier.parent (id integer PRIMARY KEY) PARTITION BY LIST (id);
    CREATE TABLE earlier.second_child (id integer PRIMARY KEY);
    CREATE TABLE public.lookup_idx (id integer);
    CREATE TEMP TABLE temp_shadow (id integer CONSTRAINT guarded CHECK (id > 0));
    CREATE TABLE earlier.inheritance_parent (id integer);
  END IF;
END $$;

DROP TABLE items;
ALTER TABLE items DROP COLUMN extra;
CREATE TABLE middle.create_child () INHERITS (inheritance_parent);
ALTER TABLE middle.inheritance_child INHERIT inheritance_parent;

DO $$ BEGIN
  IF current_setting('application_name') = 'attach' THEN
    EXECUTE 'ALTER TABLE parent ATTACH PARTITION middle.child FOR VALUES IN (1)';
    EXECUTE 'ALTER TABLE middle.parent ATTACH PARTITION second_child FOR VALUES IN (2)';
  END IF;
  IF to_regclass('external_child') IS NOT NULL THEN
    EXECUTE 'ALTER TABLE middle.parent ATTACH PARTITION external_child FOR VALUES IN (3)';
  END IF;
  IF current_setting('application_name') = 'drop' THEN
    ALTER TABLE parent DROP COLUMN id CASCADE;
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_indexes
    WHERE schemaname = 'public' AND tablename = 'lookup_target' AND indexname = 'lookup_idx') THEN
    CREATE UNIQUE INDEX IF NOT EXISTS lookup_idx ON public.lookup_target (id);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conrelid = 'temp_shadow'::regclass AND conname = 'guarded') THEN
    ALTER TABLE public.temp_shadow ADD CONSTRAINT guarded UNIQUE (id);
  END IF;
END $$;
