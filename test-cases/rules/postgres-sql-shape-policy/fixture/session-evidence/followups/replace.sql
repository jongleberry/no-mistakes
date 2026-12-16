DROP TABLE replaced;
CREATE TABLE replaced(active boolean);
ALTER TABLE replaced INHERIT new_parent;
ALTER TABLE public.old_parent ALTER COLUMN active TYPE integer USING active::integer;
SELECT count(active) FROM replaced;
