CREATE TABLE partition_owner (id int) PARTITION BY RANGE (id);
CREATE TABLE partition_child (id int, CONSTRAINT legal CHECK (id <> 5));
ALTER TABLE partition_owner ATTACH PARTITION partition_child DEFAULT;
ALTER TABLE partition_owner ADD CONSTRAINT legal CHECK (id <> 5);

CREATE TABLE ordinary_owner (id int);
CREATE TABLE ordinary_child (CONSTRAINT legal CHECK (id <> 5)) INHERITS (ordinary_owner);
ALTER TABLE ordinary_owner ADD CONSTRAINT legal CHECK (id <> 5);

CREATE TABLE qualified_left (id int, CONSTRAINT positive CHECK (qualified_left.id > 0));
CREATE TABLE qualified_right (id int, CONSTRAINT positive CHECK (public.qualified_right.id > 0));
CREATE TABLE qualified_merged () INHERITS (qualified_left, qualified_right);
