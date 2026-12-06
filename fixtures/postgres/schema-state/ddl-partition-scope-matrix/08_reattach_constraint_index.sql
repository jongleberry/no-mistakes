CREATE TABLE keyed_root (id int PRIMARY KEY) PARTITION BY RANGE (id);
CREATE TABLE keyed_leaf PARTITION OF keyed_root DEFAULT;
ALTER INDEX keyed_root_pkey ATTACH PARTITION keyed_leaf_pkey;
