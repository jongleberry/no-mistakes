CREATE TABLE external_fk_root (id int) PARTITION BY RANGE (id);
CREATE TABLE external_fk_leaf PARTITION OF external_fk_root DEFAULT;
CREATE TABLE unrelated (id int);
ALTER TABLE external_fk_root ADD CONSTRAINT external_fk
    FOREIGN KEY (id) REFERENCES unobserved_target (id);
