CREATE TABLE public.owner_parent (id integer PRIMARY KEY);
CREATE TABLE public.sequence_owner (id integer);
CREATE SEQUENCE public.owned_child OWNED BY public.sequence_owner.id;
DO $$ BEGIN
  IF current_setting('migration.drop_sequence_owner', true) = 'on' THEN
    DROP TABLE public.sequence_owner;
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_class
    WHERE relname = 'owned_child' AND relnamespace = 'public'::regnamespace) THEN
    CREATE TABLE public.owned_child () INHERITS (public.owner_parent);
  END IF;
END $$;

CREATE TABLE public.drop_parent (id integer PRIMARY KEY);
CREATE SEQUENCE public.possible_child;
DO $$ BEGIN
  IF current_setting('migration.drop_standalone_sequence', true) = 'on' THEN
    DROP SEQUENCE public.possible_child;
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_class
    WHERE relname = 'possible_child' AND relnamespace = 'public'::regnamespace) THEN
    CREATE TABLE public.possible_child () INHERITS (public.drop_parent);
  END IF;
END $$;
