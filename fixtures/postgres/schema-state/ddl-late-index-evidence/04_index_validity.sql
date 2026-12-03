CREATE TABLE invalid_owner (id int) PARTITION BY RANGE (id);
CREATE TABLE invalid_child PARTITION OF invalid_owner DEFAULT;
CREATE UNIQUE INDEX pending_key ON ONLY invalid_owner (id);
ALTER TABLE invalid_owner DETACH PARTITION invalid_child;

CREATE TABLE valid_owner (id int) PARTITION BY RANGE (id);
CREATE TABLE valid_child PARTITION OF valid_owner DEFAULT;
CREATE INDEX complete_key ON valid_owner (id);
ALTER TABLE valid_owner DETACH PARTITION valid_child;
