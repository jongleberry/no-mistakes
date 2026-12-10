CREATE TABLE archive_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE isolated_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE isolated_events_default PARTITION OF isolated_events DEFAULT;

DO $migration$
BEGIN
  IF current_setting('app.attach_archive', true) = 'on' THEN
    ALTER TABLE archive_events ATTACH PARTITION public.external_archive DEFAULT;
  END IF;
END
$migration$;
