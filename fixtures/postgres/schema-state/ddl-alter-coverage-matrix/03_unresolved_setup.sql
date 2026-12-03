CREATE TABLE observed_root (id int) PARTITION BY RANGE (id);
CREATE TABLE observed_child (id int);
CREATE TABLE observed_parent (
    id int PRIMARY KEY,
    old_id int,
    CONSTRAINT observed_positive CHECK (id > 0)
);
CREATE TABLE observed_ref (id int REFERENCES observed_parent);
ALTER TABLE observed_parent ADD CONSTRAINT observed_exclusion
    EXCLUDE USING btree (old_id WITH =);
