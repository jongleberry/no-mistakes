ALTER TABLE observed_child INHERIT external_parent;
ALTER TABLE observed_parent DROP CONSTRAINT IF EXISTS external_constraint CASCADE;
