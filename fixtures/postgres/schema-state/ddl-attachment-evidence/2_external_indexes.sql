CREATE INDEX external_child_idx ON missing_child (id);
CREATE INDEX external_parent_idx ON ONLY missing_parent (id);
