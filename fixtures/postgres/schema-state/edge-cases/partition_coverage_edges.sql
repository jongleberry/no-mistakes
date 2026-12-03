CREATE TABLE partition_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE detached_child PARTITION OF partition_parent DEFAULT;
ALTER TABLE partition_parent DETACH PARTITION detached_child;

CREATE TABLE inheritance_parent (id integer);
CREATE TABLE inheritance_child (id integer);
ALTER TABLE inheritance_child INHERIT inheritance_parent;

CREATE TABLE dropped_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE dropped_partition PARTITION OF dropped_parent DEFAULT;
DROP TABLE dropped_parent;
