CREATE TABLE stable (id integer PRIMARY KEY);
SELECT set_config('search_path', current_setting('app.schema'), false);
CREATE TABLE unknown_shadow (id integer);
SET search_path = public;
CREATE TABLE IF NOT EXISTS public.unknown_shadow (
    id integer PRIMARY KEY
);
CREATE TABLE IF NOT EXISTS public.other_table (
    id integer PRIMARY KEY
);
