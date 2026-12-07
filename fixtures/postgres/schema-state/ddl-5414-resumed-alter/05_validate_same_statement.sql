CREATE TABLE fk_targets (id int PRIMARY KEY);
CREATE TABLE fk_owner (id int);
ALTER TABLE fk_owner
    ADD CONSTRAINT fk_checked FOREIGN KEY (id) REFERENCES fk_targets NOT VALID,
    VALIDATE CONSTRAINT fk_checked;

CREATE TABLE reverse_fk_owner (id int);
ALTER TABLE reverse_fk_owner
    VALIDATE CONSTRAINT reverse_fk_checked,
    ADD CONSTRAINT reverse_fk_checked FOREIGN KEY (id) REFERENCES fk_targets NOT VALID;
