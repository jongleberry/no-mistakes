CREATE EXTENSION postgres_fdw;

CREATE SERVER direct_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE TABLE direct (id integer) PARTITION BY RANGE (id);
CREATE TABLE direct_default PARTITION OF direct DEFAULT;
CREATE FOREIGN TABLE direct_archive PARTITION OF direct
  FOR VALUES FROM (MINVALUE) TO (100) SERVER direct_server;

DO $migration$
BEGIN
  DROP FOREIGN TABLE direct_archive CASCADE;
  RAISE EXCEPTION 'rollback the direct drop';
EXCEPTION
  WHEN raise_exception THEN NULL;
END
$migration$;

CREATE SERVER escaped_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE TABLE escaped (id integer) PARTITION BY RANGE (id);
CREATE TABLE escaped_default PARTITION OF escaped DEFAULT;
CREATE FOREIGN TABLE escaped_archive PARTITION OF escaped
  FOR VALUES FROM (MINVALUE) TO (100) SERVER escaped_server;

DO E'\x42EGIN\n
  EXECUTE $command$DROP SERVER escaped_server CASCADE$command$;
  RAISE EXCEPTION ''rollback the dynamic drop'';
EXCEPTION
  WHEN raise_exception THEN NULL;
END';

CREATE SERVER loop_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE TABLE looped (id integer) PARTITION BY RANGE (id);
CREATE TABLE looped_default PARTITION OF looped DEFAULT;
CREATE FOREIGN TABLE looped_archive PARTITION OF looped
  FOR VALUES FROM (MINVALUE) TO (100) SERVER loop_server;

DO $migration$
DECLARE
  item boolean;
BEGIN
  FOREACH item IN ARRAY array_remove(ARRAY[false], 1 = 2) LOOP
    NULL;
    DROP SERVER loop_server CASCADE;
  END LOOP;
END
$migration$;

CREATE FOREIGN DATA WRAPPER original_wrapper;
CREATE SERVER renamed_server FOREIGN DATA WRAPPER original_wrapper;
CREATE TABLE renamed (id integer) PARTITION BY RANGE (id);
CREATE TABLE renamed_default PARTITION OF renamed DEFAULT;
CREATE FOREIGN TABLE renamed_archive PARTITION OF renamed
  FOR VALUES FROM (MINVALUE) TO (100) SERVER renamed_server;

DO $migration$
BEGIN
  IF current_setting('application_name') = 'rename wrapper' THEN
    ALTER FOREIGN DATA WRAPPER original_wrapper RENAME TO renamed_wrapper;
  END IF;
END
$migration$;

DROP SERVER renamed_server CASCADE;

CREATE FOREIGN DATA WRAPPER possible_wrapper;
CREATE SERVER wrapper_server FOREIGN DATA WRAPPER possible_wrapper;
CREATE TABLE wrapper_case (id integer) PARTITION BY RANGE (id);
CREATE TABLE wrapper_case_default PARTITION OF wrapper_case DEFAULT;
CREATE FOREIGN TABLE wrapper_case_archive PARTITION OF wrapper_case
  FOR VALUES FROM (MINVALUE) TO (100) SERVER wrapper_server;

DO $migration$
BEGIN
  IF current_setting('application_name') = 'rename wrapper' THEN
    ALTER FOREIGN DATA WRAPPER possible_wrapper RENAME TO alternate_wrapper;
  END IF;
END
$migration$;

DROP FOREIGN DATA WRAPPER IF EXISTS alternate_wrapper CASCADE;

CREATE SERVER escaped_direct_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE TABLE escaped_direct (id integer) PARTITION BY RANGE (id);
CREATE TABLE escaped_direct_default PARTITION OF escaped_direct DEFAULT;
CREATE FOREIGN TABLE escaped_direct_archive PARTITION OF escaped_direct
  FOR VALUES FROM (MINVALUE) TO (100) SERVER escaped_direct_server;

DO E'\x42EGIN\n  DROP SERVER escaped_direct_server CASCADE;\nEND';

CREATE SERVER escaped_skip_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE TABLE escaped_skip (id integer) PARTITION BY RANGE (id);
CREATE TABLE escaped_skip_default PARTITION OF escaped_skip DEFAULT;
CREATE FOREIGN TABLE escaped_skip_archive PARTITION OF escaped_skip
  FOR VALUES FROM (MINVALUE) TO (100) SERVER escaped_skip_server;

DO E'BEGIN\n  RETURN;\n  DROP SERVER escaped_skip_server CASCADE;\nEND';
