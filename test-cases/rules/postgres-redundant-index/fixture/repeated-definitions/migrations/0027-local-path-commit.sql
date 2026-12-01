BEGIN;
SET LOCAL search_path TO tenant, public;
COMMIT;
CREATE FUNCTION path_after_local_commit() RETURNS int LANGUAGE sql AS $$ SELECT 1 $$;
