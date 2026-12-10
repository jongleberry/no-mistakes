DO $migration$
BEGIN
  IF current_setting('app.detach_archive', true) = 'yes' THEN
    NULL;
    ALTER TABLE events DETACH PARTITION events_archive;
  END IF;
END
$migration$;
DROP TABLE events CASCADE;
