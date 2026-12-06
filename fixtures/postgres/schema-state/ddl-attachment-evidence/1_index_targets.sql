CREATE TABLE missing_child_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE missing_child PARTITION OF missing_child_parent DEFAULT;
CREATE INDEX missing_child_parent_idx ON ONLY missing_child_parent (id);

CREATE TABLE missing_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE missing_parent_child PARTITION OF missing_parent DEFAULT;
CREATE INDEX missing_parent_child_idx ON missing_parent_child (id);

CREATE TABLE conditional_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE conditional_child PARTITION OF conditional_parent DEFAULT;
CREATE INDEX conditional_parent_idx ON ONLY conditional_parent (id);
CREATE INDEX conditional_child_idx ON conditional_child (id);

CREATE TABLE repeated_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE repeated_child PARTITION OF repeated_parent DEFAULT;
CREATE INDEX repeated_parent_idx ON ONLY repeated_parent (id);
CREATE INDEX repeated_child_idx ON repeated_child (id);
CREATE INDEX unrelated_child_idx ON repeated_child (id DESC);
