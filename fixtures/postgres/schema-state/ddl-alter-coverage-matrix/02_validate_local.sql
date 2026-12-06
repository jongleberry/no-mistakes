CREATE TABLE validation_target (id int PRIMARY KEY);
CREATE TABLE validation_source (id int);
CREATE TABLE validation_child () INHERITS (validation_source);
ALTER TABLE validation_source ADD CONSTRAINT validation_fk
    FOREIGN KEY (id) REFERENCES validation_target NOT VALID;
ALTER TABLE ONLY validation_source ADD CONSTRAINT local_positive
    CHECK (id > 0) NO INHERIT NOT VALID;
ALTER TABLE validation_source VALIDATE CONSTRAINT validation_fk;
ALTER TABLE ONLY validation_source VALIDATE CONSTRAINT local_positive;
ALTER TABLE validation_source RENAME CONSTRAINT local_positive TO local_nonzero;
ALTER TABLE validation_source DROP CONSTRAINT local_nonzero;
