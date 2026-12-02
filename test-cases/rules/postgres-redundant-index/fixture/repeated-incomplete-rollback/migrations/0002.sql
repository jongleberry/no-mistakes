ROLLBACK;
CREATE INDEX broken_index ON ;
DROP TABLE recreated_child;
CREATE TABLE recreated_child () INHERITS (parent);
