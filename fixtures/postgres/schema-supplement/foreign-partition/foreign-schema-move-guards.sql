CREATE EXTENSION postgres_fdw;
CREATE SERVER archive FOREIGN DATA WRAPPER postgres_fdw;
CREATE SCHEMA archive_history;

CREATE TABLE public.local_rows (id integer);
DO $migration$
BEGIN
  ALTER FOREIGN TABLE public.local_rows SET SCHEMA archive_history;
EXCEPTION
  WHEN wrong_object_type THEN NULL;
END
$migration$;

CREATE FOREIGN TABLE public.remote_rows (id integer) SERVER archive;
DO $migration$
BEGIN
  IF current_setting('app.move_remote_rows', true) = 'yes' THEN
    ALTER FOREIGN TABLE public.remote_rows SET SCHEMA archive_history;
  END IF;
END
$migration$;
