CREATE TABLE IF NOT EXISTS archive.next (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
UPDATE archive.next SET g = 2;
DROP TABLE archive.next;
ALTER VIEW IF EXISTS public.next SET SCHEMA archive;
