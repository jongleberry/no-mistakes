CREATE OR REPLACE FUNCTION path_after_local_rollback() RETURNS int LANGUAGE sql AS $$ SELECT 2 $$;
BEGIN;
SET search_path TO tenant, public;
ROLLBACK;
CREATE FUNCTION path_after_session_rollback() RETURNS int LANGUAGE sql AS $$ SELECT 1 $$;
