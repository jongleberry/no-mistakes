CREATE TABLE check_source (id int);
ALTER TABLE check_source ADD CONSTRAINT positive CHECK (id > 0) NOT VALID;
ALTER TABLE check_source ADD FOREIGN KEY (id) REFERENCES external_key_owner (id);
CREATE TABLE check_descendant (
    CONSTRAINT own_check CHECK (id <> 5)
) INHERITS (check_source);
ALTER TABLE check_source VALIDATE CONSTRAINT positive;
ALTER TABLE check_source RENAME CONSTRAINT positive TO renamed;
