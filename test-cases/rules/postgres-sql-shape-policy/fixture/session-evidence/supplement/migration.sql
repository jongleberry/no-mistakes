CREATE SCHEMA analyst;
CREATE TABLE public.flags(active integer);
CREATE TABLE analyst.flags(active boolean);
BEGIN;
ALTER TABLE flags RENAME COLUMN active TO enabled;
SELECT COUNT(enabled) FROM analyst.flags;
COMMIT;
