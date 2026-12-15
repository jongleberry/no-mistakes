CREATE TABLE public.v (id int, g int GENERATED ALWAYS AS (id + 1) STORED);
CREATE TEMP TABLE seed (id int);
SET search_path TO pg_temp, public;
CREATE VIEW v AS SELECT 1;
DISCARD TEMP;
UPDATE v SET g = 1;
