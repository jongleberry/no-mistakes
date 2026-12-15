BEGIN;
CREATE TABLE public.items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
ALTER TABLE public.items SET SCHEMA archive;
SELECT * FROM archive.items WHERE g = 'x';
UPDATE archive.items SET g = 'x';
CREATE VIEW moved AS SELECT * FROM archive.items WHERE g = 'x';
ROLLBACK;
SELECT * FROM archive.items WHERE g = 'x';
UPDATE archive.items SET g = 'x';
