CREATE OR REPLACE FUNCTION path_after_session_rollback() RETURNS int LANGUAGE sql AS $$ SELECT 2 $$;
SET LOCAL search_path TO tenant, public;
CREATE TEMP TABLE file_scratch (id integer) ON COMMIT DROP;
CREATE INDEX file_scratch_idx ON file_scratch (id);
