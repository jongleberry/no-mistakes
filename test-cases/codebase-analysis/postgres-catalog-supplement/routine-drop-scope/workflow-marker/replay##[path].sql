CREATE SCHEMA app;
DROP ROUTINE IF EXISTS app."legacy##[review-fixture]::marker"() RESTRICT;
CREATE FUNCTION app."copy##[routine]"() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
CREATE FUNCTION app.original() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
