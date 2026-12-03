CREATE TABLE check_parent (id int);
ALTER TABLE check_parent ADD CONSTRAINT amount_valid CHECK (id > 0) NOT VALID;
CREATE TABLE validated_local (
    CONSTRAINT amount_valid CHECK (id > 0)
) INHERITS (check_parent);
