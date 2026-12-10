CREATE SERVER membership_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE FOREIGN TABLE remote_memberships (id integer) SERVER membership_server;
CREATE FOREIGN TABLE optional_remote (id integer) SERVER membership_server;
CREATE TABLE accounts (id integer PRIMARY KEY);
ALTER TABLE accounts ENABLE ROW LEVEL SECURITY;
CREATE POLICY visible_members ON accounts USING (EXISTS (SELECT 1 FROM public.remote_memberships));

CREATE TABLE local_accounts (id integer PRIMARY KEY);
ALTER TABLE local_accounts ENABLE ROW LEVEL SECURITY;
CREATE POLICY visible_local ON local_accounts USING (id > 0);

DO $migration$
BEGIN
  IF current_setting('application_name') = 'psql' THEN
    EXECUTE 'DROP FOREIGN TABLE public.remote_memberships CASCADE';
    EXECUTE 'DROP FOREIGN TABLE public.optional_remote';
    EXECUTE 'DROP FOREIGN TABLE IF EXISTS public.missing_remote';
    BEGIN
      EXECUTE 'DROP FOREIGN TABLE IF EXISTS public.local_accounts';
    EXCEPTION
      WHEN wrong_object_type THEN NULL;
    END;
  END IF;
END
$migration$;
