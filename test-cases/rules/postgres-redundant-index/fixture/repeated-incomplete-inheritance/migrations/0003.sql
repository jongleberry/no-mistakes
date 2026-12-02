CREATE INDEX child_drop_idx ON child (removed);
CREATE INDEX child_rename_idx ON child (renamed);
CREATE TABLE fresh_child (removed integer);
CREATE INDEX fresh_idx ON fresh_child (removed);
