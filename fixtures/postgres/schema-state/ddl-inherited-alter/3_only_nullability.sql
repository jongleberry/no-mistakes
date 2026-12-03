CREATE TABLE only_set_parent (id integer);
CREATE TABLE only_set_existing () INHERITS (only_set_parent);
ALTER TABLE ONLY only_set_parent ALTER COLUMN id SET NOT NULL;
CREATE TABLE only_set_later () INHERITS (only_set_parent);

CREATE TABLE only_without_children (id integer);
ALTER TABLE ONLY only_without_children ALTER COLUMN id SET NOT NULL;
CREATE TABLE later_inherits_not_null () INHERITS (only_without_children);

CREATE TABLE only_drop_parent (id integer NOT NULL);
CREATE TABLE only_drop_child () INHERITS (only_drop_parent);
CREATE TABLE only_drop_grandchild () INHERITS (only_drop_child);
ALTER TABLE ONLY only_drop_parent ALTER COLUMN id DROP NOT NULL;
ALTER TABLE only_drop_parent ALTER COLUMN id SET NOT NULL;
ALTER TABLE only_drop_parent ALTER COLUMN id DROP NOT NULL;

CREATE TABLE first_parent (id integer NOT NULL);
CREATE TABLE second_parent (id integer NOT NULL);
CREATE TABLE multiple_parents () INHERITS (first_parent, second_parent);
ALTER TABLE ONLY first_parent ALTER COLUMN id DROP NOT NULL;
ALTER TABLE second_parent ALTER COLUMN id DROP NOT NULL;
