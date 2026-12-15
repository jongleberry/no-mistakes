CREATE TABLE public.items (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
SET search_path TO public;
INSERT INTO items (id) VALUES (1);
SET search_path TO audit;
INSERT INTO items (id) VALUES (2);
SET search_path TO reporting;
INSERT INTO items (id) VALUES (3);
