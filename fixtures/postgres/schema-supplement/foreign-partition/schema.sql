CREATE EXTENSION postgres_fdw;
CREATE SERVER archive FOREIGN DATA WRAPPER postgres_fdw;
CREATE SERVER IF NOT EXISTS "Live Archive" FOREIGN DATA WRAPPER postgres_fdw;

CREATE TABLE events (id integer, bucket_id integer, account_id uuid) PARTITION BY RANGE (id);
CREATE INDEX events_id_idx ON events (id);
CREATE TABLE events_default PARTITION OF events DEFAULT;
CREATE FOREIGN TABLE events_archive PARTITION OF events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER archive;

CREATE TABLE local_archive (LIKE events_archive INCLUDING INDEXES);

CREATE TABLE ranged_events (id integer, account_id uuid) PARTITION BY RANGE (id);
CREATE TABLE ranged_events_first PARTITION OF ranged_events
  FOR VALUES FROM (MINVALUE) TO (100);

CREATE TABLE live_events (id integer, account_id uuid) PARTITION BY RANGE (id);
CREATE INDEX live_events_id_idx ON live_events (id);
CREATE TABLE live_events_default PARTITION OF live_events DEFAULT;
CREATE FOREIGN TABLE live_events_archive (id integer, account_id uuid) SERVER "Live Archive";
ALTER TABLE live_events ATTACH PARTITION live_events_archive
  FOR VALUES FROM (MINVALUE) TO (100);
CREATE INDEX live_events_account_id_idx ON live_events (account_id);
CREATE TABLE local_live_archive (LIKE live_events_archive INCLUDING INDEXES);
ALTER SERVER "Live Archive" RENAME TO retired_archive;
DROP SERVER IF EXISTS retired_archive, unused_archive CASCADE;

CREATE FOREIGN DATA WRAPPER wrapper_name_longer_than_postgresql_allows_for_foreign_data_wrapper_objects NO HANDLER NO VALIDATOR;
CREATE SERVER server_name_longer_than_postgresql_allows_for_foreign_archive_server_objects FOREIGN DATA WRAPPER wrapper_name_longer_than_postgresql_allows_for_foreign_data_wrapper_objects;
CREATE FOREIGN TABLE discarded_archive PARTITION OF live_events
  FOR VALUES FROM (100) TO (200) SERVER server_name_longer_than_postgresql_allows_for_foreign_archive_server_objects;
ALTER FOREIGN DATA WRAPPER wrapper_name_longer_than_postgresql_allows_for_foreign_data_wrapper_objects RENAME TO retired_wrapper;
DROP FOREIGN DATA WRAPPER retired_wrapper CASCADE;
ALTER SERVER archive VERSION '1';
DROP SERVER IF EXISTS missing_control RESTRICT;

BEGIN;
DROP SERVER archive CASCADE;
ROLLBACK;

CREATE TABLE explicit_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE explicit_events_default PARTITION OF explicit_events DEFAULT;
CREATE FOREIGN TABLE explicit_events_archive PARTITION OF explicit_events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER archive;
CREATE INDEX explicit_events_only ON ONLY explicit_events (id);
CREATE INDEX explicit_events_default_idx ON explicit_events_default (id);
ALTER INDEX explicit_events_only ATTACH PARTITION explicit_events_default_idx;
