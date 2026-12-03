CREATE TABLE diamond_root (id integer, gone integer, CONSTRAINT gone_check CHECK (id > 0));
CREATE TABLE zz_diamond_middle () INHERITS (diamond_root);
CREATE TABLE aa_diamond_leaf () INHERITS (diamond_root, zz_diamond_middle);
ALTER TABLE diamond_root DROP CONSTRAINT gone_check;
ALTER TABLE diamond_root DROP COLUMN gone;

CREATE TABLE check_parent (id integer);
CREATE TABLE check_child () INHERITS (check_parent);
CREATE TABLE check_grandchild () INHERITS (check_child);
ALTER TABLE check_parent ADD CONSTRAINT positive_id CHECK (id > 0) NOT VALID;
