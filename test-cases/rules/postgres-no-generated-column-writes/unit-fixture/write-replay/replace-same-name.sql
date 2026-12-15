CREATE VIEW audit.v AS SELECT 1;
SET search_path TO public, audit;
CREATE OR REPLACE VIEW v AS SELECT 1;
DROP VIEW v;
CREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
UPDATE public.v SET g = 2;
