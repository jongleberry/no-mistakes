CREATE TABLE parent (id text);
ALTER TABLE parent ADD CONSTRAINT parent_key UNIQUE (id);
CREATE TABLE child (id bigint PRIMARY KEY, parent_id text);
ALTER TABLE child ADD CONSTRAINT child_parent_fk FOREIGN KEY (parent_id) REFERENCES parent (id);
CREATE INDEX ON child ((id + 1));
