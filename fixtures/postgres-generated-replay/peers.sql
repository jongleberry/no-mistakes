CREATE TABLE app.single_peer (id int, g int GENERATED ALWAYS AS (id + 1) STORED);
ALTER TABLE single_peer DROP COLUMN g;
ALTER TABLE app.single_peer ADD COLUMN IF NOT EXISTS g int;
INSERT INTO app.single_peer (id, g) VALUES (1, 2);

SET search_path TO app, public;
CREATE TABLE guarded_peer (id int);
ALTER TABLE IF EXISTS public.guarded_peer ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;
CREATE TABLE IF NOT EXISTS public.guarded_peer (id int, g int);
INSERT INTO public.guarded_peer (id, g) VALUES (1, 2);
CREATE TABLE mixed_peer (id int, g int);
SET search_path TO public;
CREATE TABLE mixed_peer (id int, g int GENERATED ALWAYS AS (id + 1) STORED);
CREATE TABLE public.reset_peer (id text, g text);
SET search_path TO app;
CREATE TABLE reset_peer (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
RESET search_path;
ALTER TABLE reset_peer DROP COLUMN g;
SELECT id FROM app.reset_peer WHERE g = 'x';
ALTER TABLE mixed_peer DROP COLUMN g;
ALTER TABLE public.mixed_peer ADD COLUMN IF NOT EXISTS g int;
INSERT INTO public.mixed_peer (id, g) VALUES (1, 2);

CREATE TABLE public.role_peer (id int, g int);
SET search_path TO app;
CREATE TABLE role_peer (id int);
RESET search_path;
ALTER TABLE role_peer ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;
UPDATE public.role_peer SET g = 2;
UPDATE app.role_peer SET g = 2;

CREATE SCHEMA verified;
SET search_path TO verified, public;
CREATE TABLE first_peer (id text PRIMARY KEY);
ALTER TABLE IF EXISTS verified.first_peer ADD COLUMN g text GENERATED ALWAYS AS (lower(id)) STORED;
ALTER TABLE IF EXISTS public.first_peer ADD COLUMN stray text;
SELECT id FROM verified.first_peer WHERE g = 'x';

CREATE SCHEMA scratch;
DROP SCHEMA scratch;
SET search_path TO scratch, public;
CREATE TABLE dropped_path (id int, g int GENERATED ALWAYS AS (id + 1) STORED);
ALTER TABLE public.dropped_path ADD COLUMN note text;
UPDATE public.dropped_path SET g = 7;

CREATE SCHEMA former;
ALTER SCHEMA former RENAME TO renamed;
SET search_path TO former, public;
CREATE TABLE renamed_path (id int, g int GENERATED ALWAYS AS (id + 1) STORED);
ALTER TABLE public.renamed_path ADD COLUMN note text;
UPDATE public.renamed_path SET g = 7;

RESET search_path;
CREATE TABLE public.maybe_dropped (id int, g int GENERATED ALWAYS AS (id + 1) STORED);
CREATE TABLE app.maybe_dropped (id int);
DROP TABLE maybe_dropped;
CREATE TABLE IF NOT EXISTS public.maybe_dropped (g int);
UPDATE public.maybe_dropped SET g = 7;
