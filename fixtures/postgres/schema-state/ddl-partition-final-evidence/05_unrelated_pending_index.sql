CREATE TABLE unrelated_root (id int) PARTITION BY RANGE (id);
CREATE TABLE unrelated_leaf PARTITION OF unrelated_root DEFAULT;
CREATE INDEX unrelated_pending ON ONLY unrelated_root (id);

CREATE TABLE complete_root (id int) PARTITION BY RANGE (id);
CREATE TABLE complete_leaf PARTITION OF complete_root DEFAULT;
CREATE INDEX complete_index ON complete_root (id);
ALTER TABLE complete_root DETACH PARTITION complete_leaf;
