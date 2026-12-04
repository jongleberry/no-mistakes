SET search_path TO public;
CREATE TABLE path_items (
    id text PRIMARY KEY,
    derived text GENERATED ALWAYS AS (lower(id)) STORED
);
CREATE TABLE audit.path_items (id text PRIMARY KEY, derived text);
CREATE TABLE public.path_peer (id text PRIMARY KEY);
SELECT * FROM path_items WHERE derived = 'a';
SELECT * FROM public.path_items WHERE derived = 'a';
SET search_path TO audit; SELECT * FROM path_items WHERE derived = 'a';
SET search_path TO public, audit;
SELECT * FROM path_items WHERE derived = 'a';
SELECT * FROM path_items CROSS JOIN path_peer WHERE derived = 'a';
SET search_path TO audit, public;
SELECT * FROM path_items WHERE derived = 'a';
SELECT * FROM public.path_items WHERE derived = 'a';
