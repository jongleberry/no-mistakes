CREATE SCHEMA app;
CREATE SCHEMA "Archive";
CREATE SCHEMA archive;
CREATE FUNCTION app.current_version() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
DROP ROUTINE IF EXISTS "Archive".old_version(integer), archive.other_version() RESTRICT;
