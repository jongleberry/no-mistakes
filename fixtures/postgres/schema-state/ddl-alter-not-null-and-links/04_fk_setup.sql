CREATE TABLE key_target (id int PRIMARY KEY);
CREATE TABLE fk_root (id int) PARTITION BY RANGE (id);
CREATE TABLE fk_middle PARTITION OF fk_root DEFAULT PARTITION BY RANGE (id);
CREATE TABLE fk_leaf PARTITION OF fk_middle DEFAULT;
ALTER TABLE fk_leaf ADD CONSTRAINT linked_fk CHECK (id > 0);
ALTER TABLE fk_root ADD CONSTRAINT linked_fk
    FOREIGN KEY (id) REFERENCES key_target NOT VALID;
CREATE TABLE ordinary_fk (id int);
ALTER TABLE ordinary_fk ADD CONSTRAINT independent_fk
    FOREIGN KEY (id) REFERENCES key_target NOT VALID;
