CREATE TABLE events (id int) PARTITION BY LIST (id);
CREATE INDEX ON events (id);
CREATE TABLE original PARTITION OF events FOR VALUES IN (1);
CREATE TABLE other_table (id int);
DO $$ BEGIN
  IF current_setting('migration.rename', true) = 'on' THEN
    EXECUTE 'ALTER TABLE original RENAME TO renamed';
  END IF;
END $$;
CREATE INDEX ON other_table (id);
