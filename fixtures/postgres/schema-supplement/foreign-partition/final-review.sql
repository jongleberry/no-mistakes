CREATE EXTENSION postgres_fdw;

CREATE TABLE retired (id integer) PARTITION BY RANGE (id);
CREATE TABLE retired_archive PARTITION OF retired FOR VALUES FROM (0) TO (100);
DO $migration$
BEGIN
  ALTER TABLE retired DETACH PARTITION retired_archive;
  RAISE EXCEPTION 'restore attachment';
EXCEPTION
  WHEN raise_exception THEN NULL;
END
$migration$;
DROP TABLE retired;

CREATE TABLE unrelated (id integer) PARTITION BY RANGE (id);
CREATE TABLE unrelated_range PARTITION OF unrelated FOR VALUES FROM (0) TO (100);

CREATE TABLE renamed (id integer) PARTITION BY RANGE (id);
CREATE TABLE renamed_default PARTITION OF renamed DEFAULT;
CREATE TABLE renamed_archive PARTITION OF renamed FOR VALUES FROM (0) TO (100);
DO $migration$
BEGIN
  ALTER TABLE renamed_archive RENAME TO rename_candidate;
  RAISE EXCEPTION 'restore original name';
EXCEPTION
  WHEN raise_exception THEN NULL;
END
$migration$;
DROP TABLE IF EXISTS rename_candidate;

CREATE SERVER original_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE TABLE handled (id integer) PARTITION BY RANGE (id);
CREATE TABLE handled_default PARTITION OF handled DEFAULT;
CREATE FOREIGN TABLE handled_archive PARTITION OF handled
  FOR VALUES FROM (0) TO (100) SERVER original_server;
DO $migration$
BEGIN
  BEGIN
    RAISE EXCEPTION 'handle this in the outer block';
  END;
  DROP FOREIGN TABLE handled_archive;
EXCEPTION
  WHEN raise_exception THEN ALTER SERVER original_server RENAME TO handled_server;
END
$migration$;
DROP SERVER IF EXISTS original_server CASCADE;

CREATE SERVER first_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE SERVER second_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE TABLE replaced (id integer) PARTITION BY RANGE (id);
CREATE TABLE replaced_default PARTITION OF replaced DEFAULT;
CREATE FOREIGN TABLE replacement (id integer) SERVER first_server;
DO $migration$
BEGIN
  IF current_setting('app.replace_archive', true) = 'yes' THEN
    DROP FOREIGN TABLE replacement;
  END IF;
END
$migration$;
CREATE FOREIGN TABLE IF NOT EXISTS replacement (id integer) SERVER second_server;
ALTER TABLE replaced ATTACH PARTITION replacement FOR VALUES FROM (0) TO (100);
DROP SERVER first_server CASCADE;

CREATE TABLE sole_default (id integer) PARTITION BY RANGE (id);
CREATE TABLE sole_default_child PARTITION OF sole_default DEFAULT;

CREATE SCHEMA archive_history;
CREATE SERVER moved_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE TABLE moved (id integer) PARTITION BY RANGE (id);
CREATE TABLE moved_default PARTITION OF moved DEFAULT;
CREATE FOREIGN TABLE public.moved_archive PARTITION OF moved
  FOR VALUES FROM (0) TO (100) SERVER moved_server;
ALTER FOREIGN TABLE public.moved_archive SET SCHEMA archive_history;
CREATE TABLE public.moved_archive (id integer);

CREATE TABLE escape_moved (id integer) PARTITION BY RANGE (id);
CREATE TABLE escape_moved_default PARTITION OF escape_moved DEFAULT;
CREATE FOREIGN TABLE public.escape_moved_archive PARTITION OF escape_moved
  FOR VALUES FROM (0) TO (100) SERVER moved_server;
DO E'BEGIN\n  ALTER FOREIGN TABLE public.escape_moved_archive SET SCHEMA archive_history;\nEND';
CREATE TABLE public.escape_moved_archive (id integer);

CREATE TABLE maybe_moved (id integer) PARTITION BY RANGE (id);
CREATE TABLE maybe_moved_default PARTITION OF maybe_moved DEFAULT;
CREATE FOREIGN TABLE public.maybe_moved_archive PARTITION OF maybe_moved
  FOR VALUES FROM (0) TO (100) SERVER moved_server;
DO $migration$
BEGIN
  ALTER FOREIGN TABLE public.maybe_moved_archive SET SCHEMA archive_history;
  RAISE EXCEPTION 'restore original schema';
EXCEPTION
  WHEN raise_exception THEN NULL;
END
$migration$;
DROP FOREIGN TABLE IF EXISTS archive_history.maybe_moved_archive;

DO $migration$
BEGIN
  ALTER TABLE sole_default_child RENAME TO sole_default_current;
EXCEPTION
  WHEN duplicate_table THEN NULL;
END
$migration$;
