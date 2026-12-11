CREATE SCHEMA app;
CREATE TYPE app.json AS ENUM ('pending');
SELECT pg_catalog.set_config('search_path', 'app' || ',pg_catalog,public', false);
CREATE TABLE public.bare_json (payload json);
CREATE TABLE public.qualified_json (payload pg_catalog.json);
