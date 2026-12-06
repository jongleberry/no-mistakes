CREATE TABLE ancestor (id int) PARTITION BY RANGE (id);
CREATE TABLE index_branch PARTITION OF ancestor DEFAULT PARTITION BY RANGE (id);
CREATE TABLE index_leaf PARTITION OF index_branch DEFAULT;
CREATE INDEX pending_branch ON ONLY index_branch (id);
CREATE INDEX pending_ancestor ON ancestor (id);
ALTER TABLE index_branch DETACH PARTITION index_leaf;
