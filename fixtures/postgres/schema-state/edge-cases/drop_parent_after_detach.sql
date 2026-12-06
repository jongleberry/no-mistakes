CREATE TABLE partition_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE attached_child PARTITION OF partition_parent FOR VALUES FROM (1) TO (100);
CREATE TABLE detached_child PARTITION OF partition_parent DEFAULT;
ALTER TABLE partition_parent DETACH PARTITION detached_child;
DROP TABLE partition_parent;
