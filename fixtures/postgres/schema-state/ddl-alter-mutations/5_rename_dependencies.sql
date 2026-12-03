CREATE TABLE anchor (id serial PRIMARY KEY);
CREATE TABLE partition_root (
    id integer PRIMARY KEY,
    anchor_id integer,
    CONSTRAINT anchor_link FOREIGN KEY (anchor_id) REFERENCES anchor,
    CONSTRAINT valid_id CHECK (id > 0)
) PARTITION BY RANGE (id);
CREATE TABLE partition_child PARTITION OF partition_root DEFAULT;
ALTER TABLE partition_root RENAME CONSTRAINT valid_id TO positive_id;
ALTER TABLE partition_root RENAME CONSTRAINT anchor_link TO endpoint_link;
ALTER TABLE partition_root RENAME TO partition_parent;
ALTER TABLE anchor RENAME TO endpoint;

CREATE TABLE inheritance_root (id integer, CONSTRAINT inherited_check CHECK (id > 0));
CREATE TABLE inheritance_child () INHERITS (inheritance_root);
ALTER TABLE inheritance_root RENAME CONSTRAINT inherited_check TO positive_inherited_id;
ALTER TABLE inheritance_root RENAME TO inheritance_parent;
