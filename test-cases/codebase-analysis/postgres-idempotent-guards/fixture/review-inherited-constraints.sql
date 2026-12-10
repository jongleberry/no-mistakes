CREATE SCHEMA replay_names;
CREATE TABLE replay_names.optional_value (id integer);
CREATE TABLE replay_names.required_value (id integer CONSTRAINT inherited_required NOT NULL);
CREATE TABLE replay_names.merged_value ()
  INHERITS (replay_names.optional_value, replay_names.required_value);
CREATE TABLE replay_names.local_value (id integer CONSTRAINT local_required NOT NULL)
  INHERITS (replay_names.optional_value);
CREATE TABLE replay_names.overridden_value (id integer CONSTRAINT local_override NOT NULL)
  INHERITS (replay_names.required_value);
CREATE TABLE replay_names.other_required_value (id integer CONSTRAINT other_required NOT NULL);
CREATE TABLE replay_names.multiple_sources ()
  INHERITS (replay_names.required_value, replay_names.other_required_value);
CREATE TABLE replay_names.unnamed_override (id integer NOT NULL)
  INHERITS (replay_names.required_value);
CREATE TABLE replay_names.dropped_parent (id integer CONSTRAINT removed_required NOT NULL);
CREATE TABLE replay_names.dropped_child () INHERITS (replay_names.dropped_parent);
ALTER TABLE replay_names.dropped_parent ALTER COLUMN id DROP NOT NULL;
ALTER TABLE replay_names.dropped_child ALTER COLUMN id SET NOT NULL;
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'inherited_required' AND conrelid = 'replay_names.merged_value'::regclass) THEN
    ALTER TABLE replay_names.merged_value ADD CONSTRAINT inherited_required UNIQUE (id);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'local_required' AND conrelid = 'replay_names.local_value'::regclass) THEN
    ALTER TABLE replay_names.local_value ADD CONSTRAINT local_required UNIQUE (id);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'local_override' AND conrelid = 'replay_names.overridden_value'::regclass) THEN
    ALTER TABLE replay_names.overridden_value ADD CONSTRAINT local_override UNIQUE (id);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'inherited_required' AND conrelid = 'replay_names.multiple_sources'::regclass) THEN
    ALTER TABLE replay_names.multiple_sources ADD CONSTRAINT inherited_required UNIQUE (id);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'unnamed_override_id_not_null' AND conrelid = 'replay_names.unnamed_override'::regclass) THEN
    ALTER TABLE replay_names.unnamed_override ADD CONSTRAINT unnamed_override_id_not_null UNIQUE (id);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'removed_required' AND conrelid = 'replay_names.dropped_child'::regclass) THEN
    ALTER TABLE replay_names.dropped_child ADD CONSTRAINT removed_required UNIQUE (id);
  END IF;
END $$;

CREATE TABLE replay_names.colliding_child (CONSTRAINT inherited_required CHECK (id > 0))
  INHERITS (replay_names.optional_value, replay_names.required_value);
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
      WHERE conname = 'colliding_child_id_not_null'
        AND conrelid = 'replay_names.colliding_child'::regclass) THEN
    ALTER TABLE replay_names.colliding_child
      ADD CONSTRAINT colliding_child_id_not_null UNIQUE (id);
  END IF;
END $$;
