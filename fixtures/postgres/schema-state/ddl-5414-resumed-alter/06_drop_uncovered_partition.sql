CREATE TABLE indexed_root (id int) PARTITION BY RANGE (id);
CREATE TABLE uncovered_leaf PARTITION OF indexed_root DEFAULT;
CREATE INDEX still_pending ON ONLY indexed_root (id);
DROP TABLE uncovered_leaf;

CREATE TABLE valid_root (id int) PARTITION BY RANGE (id);
CREATE TABLE valid_leaf PARTITION OF valid_root DEFAULT;
CREATE INDEX still_valid ON valid_root (id);
DROP TABLE valid_leaf;
