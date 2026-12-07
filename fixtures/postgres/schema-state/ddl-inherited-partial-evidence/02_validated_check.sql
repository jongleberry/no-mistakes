CREATE TABLE check_parent (id int);
ALTER TABLE check_parent ADD CONSTRAINT amount_valid CHECK (id > 0) NOT VALID;
CREATE TABLE validated_child () INHERITS (check_parent);
CREATE TABLE other_parent (id int);
ALTER TABLE other_parent ADD CONSTRAINT amount_valid CHECK (id > 0) NOT VALID;
CREATE TABLE validated_local (
    CONSTRAINT amount_valid CHECK (id > 0)
) INHERITS (check_parent, other_parent);

CREATE TABLE check_partitioned (id int) PARTITION BY RANGE (id);
ALTER TABLE check_partitioned ADD CONSTRAINT amount_valid CHECK (id > 0) NOT VALID;
CREATE TABLE validated_partition PARTITION OF check_partitioned DEFAULT;
