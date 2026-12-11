CREATE TABLE sole_default (id integer) PARTITION BY RANGE (id);
CREATE TABLE sole_default_child PARTITION OF sole_default DEFAULT;

DO $migration$
BEGIN
  IF current_setting('app.rename_default', true) = 'yes' THEN
    ALTER TABLE sole_default_child RENAME TO sole_default_current;
  END IF;
END
$migration$;
