CREATE SCHEMA path_scope;
CREATE TABLE path_scope.parent (id int) PARTITION BY RANGE (id);
CREATE TABLE path_scope.child PARTITION OF path_scope.parent DEFAULT;
CREATE INDEX scoped_parent_idx ON ONLY path_scope.parent (id);
CREATE INDEX scoped_child_idx ON path_scope.child (id);
