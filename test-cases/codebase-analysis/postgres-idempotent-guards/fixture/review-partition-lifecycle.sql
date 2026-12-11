CREATE SCHEMA earlier;
CREATE SCHEMA deployed;
CREATE SCHEMA fallback;
SET search_path TO earlier, deployed, fallback, public;

CREATE TABLE deployed.rename_source (id integer);
CREATE TABLE fallback.renamed_parent (id integer PRIMARY KEY);
CREATE TABLE public.inheritance_root (id integer PRIMARY KEY);
CREATE TABLE deployed.reused_name (old_column integer);
CREATE TABLE deployed.drop_root (id integer, extra integer) PARTITION BY LIST (id);
CREATE TABLE deployed.drop_leaf PARTITION OF deployed.drop_root FOR VALUES IN (1);
CREATE TABLE fallback.drop_leaf (id integer, extra integer);
CREATE TABLE deployed.view_source (id integer);
CREATE VIEW public.dependent_view AS SELECT id FROM deployed.view_source;
CREATE VIEW public.independent_view AS SELECT 1 AS id;
CREATE TABLE deployed.rename_root (id integer) PARTITION BY LIST (id);
CREATE TABLE deployed.rename_leaf PARTITION OF deployed.rename_root FOR VALUES IN (1);
CREATE TABLE deployed.attach_child (id integer) PARTITION BY RANGE (id);
CREATE TABLE deployed.attach_leaf PARTITION OF deployed.attach_child FOR VALUES FROM (0) TO (10);

DO $$ BEGIN
  IF current_setting('application_name') = 'shadow' THEN
    CREATE TABLE earlier.rename_source (id integer);
    CREATE TABLE earlier.reused_name (old_column integer);
    CREATE TABLE earlier.drop_root (id integer, extra integer);
    CREATE TABLE earlier.view_source (id integer);
    CREATE TABLE earlier.rename_leaf (id integer);
    CREATE TABLE deployed.attach_parent (id integer PRIMARY KEY) PARTITION BY RANGE (id);
  END IF;
END $$;

DROP TABLE rename_source;
ALTER TABLE IF EXISTS deployed.rename_source RENAME TO renamed_parent;
CREATE TABLE public.renamed_child () INHERITS (renamed_parent);

DROP TABLE reused_name;
CREATE TABLE IF NOT EXISTS deployed.reused_name () INHERITS (public.inheritance_root);

DROP TABLE drop_root;
ALTER TABLE drop_leaf DROP COLUMN extra;
DROP TABLE view_source CASCADE;

ALTER TABLE rename_leaf RENAME TO moved_leaf;
DROP TABLE IF EXISTS deployed.rename_leaf;

DO $$ BEGIN
  IF current_setting('application_name') <> 'skip' THEN
    EXECUTE 'ALTER TABLE IF EXISTS deployed.attach_parent ATTACH PARTITION deployed.attach_child FOR VALUES FROM (0) TO (10)';
  END IF;
END $$;

CREATE TABLE public.unrelated_reader (id integer PRIMARY KEY);
DO $$ BEGIN
  IF current_setting('application_name') = 'rename_column' THEN
    CREATE TABLE public.conditional_item (old_id integer);
    ALTER TABLE IF EXISTS public.conditional_item RENAME COLUMN old_id TO new_id;
  END IF;
END $$;

CREATE TABLE public.cascade_leaf (id integer PRIMARY KEY);
CREATE TABLE public.cascade_reader (leaf_id integer REFERENCES public.cascade_leaf (id));
DO $$ BEGIN
  IF current_setting('application_name') = 'partition_cascade' THEN
    CREATE TABLE public.cascade_parent (id integer PRIMARY KEY) PARTITION BY RANGE (id);
    EXECUTE 'ALTER TABLE public.cascade_parent ATTACH PARTITION public.cascade_leaf DEFAULT';
    EXECUTE 'ALTER TABLE IF EXISTS public.cascade_parent DROP CONSTRAINT cascade_parent_pkey CASCADE';
  END IF;
END $$;

SET search_path TO deployed, public;
CREATE TABLE deployed.shadow_parent (id integer) PARTITION BY LIST (id);
CREATE TABLE public.shadow_events (id integer);
DROP TABLE IF EXISTS deployed.shadow_events;
DO $$ BEGIN
  IF to_regclass('deployed.shadow_events') IS NOT NULL THEN
    EXECUTE 'ALTER TABLE deployed.shadow_parent ATTACH PARTITION deployed.shadow_events DEFAULT';
  END IF;
END $$;
ALTER TABLE shadow_events ADD COLUMN payload text;

CREATE TABLE public.renamed_orders (id integer PRIMARY KEY) PARTITION BY LIST (id);
CREATE TABLE public.orders_leaf PARTITION OF public.renamed_orders FOR VALUES IN (1);
CREATE TABLE public.parent_receipts (id integer REFERENCES public.renamed_orders (id));
CREATE TABLE public.leaf_receipts (id integer REFERENCES public.orders_leaf (id));
DO $$ BEGIN
  IF current_setting('application_name') = 'rename_parent' THEN
    ALTER TABLE public.renamed_orders RENAME TO archived_orders;
  END IF;
END $$;

CREATE TABLE deployed.external_shadow_parent (id integer) PARTITION BY LIST (id);
CREATE TABLE public.external_shadow_events (id integer);
DO $$ BEGIN
  IF to_regclass('deployed.external_shadow_events') IS NOT NULL THEN
    EXECUTE 'ALTER TABLE deployed.external_shadow_parent ATTACH PARTITION deployed.external_shadow_events DEFAULT';
  END IF;
END $$;
ALTER TABLE external_shadow_events ADD UNIQUE (id);

CREATE TABLE public.east_events (id integer) PARTITION BY LIST (id);
CREATE TABLE public.west_events (id integer) PARTITION BY LIST (id);
CREATE TABLE public.regional_events (id integer);
DO $$ BEGIN
  IF current_setting('application_name') = 'east' THEN
    ALTER TABLE public.east_events ATTACH PARTITION public.regional_events DEFAULT;
  ELSE
    ALTER TABLE public.west_events ATTACH PARTITION public.regional_events DEFAULT;
  END IF;
END $$;
