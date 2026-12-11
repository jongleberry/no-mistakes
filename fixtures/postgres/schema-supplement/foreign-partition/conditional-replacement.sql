CREATE EXTENSION postgres_fdw;
CREATE SERVER archive_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE FOREIGN TABLE archive (id integer) SERVER archive_server;

CREATE TABLE events_before_rename (id integer) PARTITION BY RANGE (id);
CREATE TABLE events_default PARTITION OF events_before_rename DEFAULT;
CREATE TABLE isolated (id integer) PARTITION BY RANGE (id);
CREATE TABLE isolated_default PARTITION OF isolated DEFAULT;

DO $migration$
BEGIN
  IF current_setting('application_name') = 'psql' THEN
    DROP SERVER archive_server CASCADE;
  END IF;
END
$migration$;

CREATE TABLE IF NOT EXISTS archive PARTITION OF events_before_rename
  FOR VALUES FROM (0) TO (100);
ALTER TABLE events_before_rename RENAME TO events;

CREATE SERVER transient_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE FOREIGN TABLE transient_archive (id integer) SERVER transient_server;
CREATE TABLE recreated (id integer) PARTITION BY RANGE (id);
CREATE TABLE recreated_default PARTITION OF recreated DEFAULT;

DO $migration$
BEGIN
  IF current_setting('application_name') = 'psql' THEN
    DROP SERVER transient_server CASCADE;
  END IF;
END
$migration$;

CREATE TABLE IF NOT EXISTS transient_archive PARTITION OF recreated
  FOR VALUES FROM (0) TO (100);
DROP TABLE recreated;
CREATE TABLE recreated (id integer) PARTITION BY RANGE (id);
CREATE TABLE recreated_default PARTITION OF recreated DEFAULT;
