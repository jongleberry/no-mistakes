CREATE TABLE public.duplicate_required (id integer CONSTRAINT preserved NOT NULL NOT NULL);
CREATE TABLE public.left_parent (a integer CONSTRAINT shared NOT NULL);
CREATE TABLE public.right_parent (b integer CONSTRAINT shared NOT NULL);
CREATE TABLE public.inherited_names () INHERITS (public.left_parent, public.right_parent);

DO $$ BEGIN
  IF current_setting('application_name') = 'occupied' THEN
    CREATE TABLE public.uncertain_names_id_key (id integer);
  END IF;
END $$;
CREATE TABLE public.uncertain_names (id integer UNIQUE, other integer, CONSTRAINT explicit CHECK (other > 0));
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conrelid = 'public.duplicate_required'::regclass AND conname = 'preserved') THEN
    ALTER TABLE public.duplicate_required ADD CONSTRAINT preserved CHECK (id > 0);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conrelid = 'public.inherited_names'::regclass AND conname = 'inherited_names_b_not_null') THEN
    ALTER TABLE public.inherited_names ADD CONSTRAINT inherited_names_b_not_null CHECK (b > 0);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conrelid = 'public.uncertain_names'::regclass AND conname = 'explicit') THEN
    ALTER TABLE public.uncertain_names ADD CONSTRAINT explicit UNIQUE (other);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conrelid = 'public.uncertain_names'::regclass AND conname = 'uncertain_names_id_key1') THEN
    ALTER TABLE public.uncertain_names ADD CONSTRAINT uncertain_names_id_key1 UNIQUE (other);
  END IF;
END $$;

CREATE SCHEMA "6328";
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_class
    WHERE relnamespace = '6328'::regnamespace AND relname = 'numeric_oid') THEN
    CREATE TABLE "6328".numeric_oid (id integer);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_class
    WHERE relnamespace = '"6328"'::regnamespace AND relname = 'quoted_schema') THEN
    CREATE TABLE "6328".quoted_schema (id integer);
  END IF;
END $$;

CREATE TABLE public.conditional_view_parent (id integer);
CREATE TABLE public.stable_view_parent (id integer);
CREATE VIEW public.conditional_view AS SELECT 1 AS id;
CREATE VIEW public.stable_view AS SELECT 1 AS id;
DO $$ BEGIN
  IF current_setting('application_name') = 'drop' THEN
    EXECUTE 'DROP VIEW public.conditional_view';
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_class
    WHERE relnamespace = 'public'::regnamespace AND relname = 'conditional_view') THEN
    CREATE TABLE public.conditional_view () INHERITS (public.conditional_view_parent);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_class
    WHERE relnamespace = 'public'::regnamespace AND relname = 'stable_view') THEN
    CREATE TABLE public.stable_view () INHERITS (public.stable_view_parent);
  END IF;
END $$;
