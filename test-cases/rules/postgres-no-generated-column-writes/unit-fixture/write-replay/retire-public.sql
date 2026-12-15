CREATE TABLE audit.items (id int);
CREATE TABLE keep.items (id int);
SET search_path TO app, public;
ALTER TABLE items ADD COLUMN IF NOT EXISTS g int GENERATED ALWAYS AS (id + 1) STORED;
SELECT set_config('search_path', current_user, false);
ALTER TABLE items ADD COLUMN x int;
ALTER TABLE app.items DROP COLUMN g;
ALTER TABLE public.items DROP COLUMN g;