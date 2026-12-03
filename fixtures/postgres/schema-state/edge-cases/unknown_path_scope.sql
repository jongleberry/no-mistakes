CREATE SCHEMA application;
BEGIN;
SET LOCAL search_path = application;
SELECT set_config('search_path','application' || '',false);
COMMIT;
CREATE TABLE unknown_after_commit (id integer);

RESET search_path;
BEGIN;
SELECT set_config('search_path','application' || '',true);
COMMIT;
CREATE TABLE public_after_local (id integer);
