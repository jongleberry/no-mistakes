CREATE TABLE key_owner (id int PRIMARY KEY);
CREATE TABLE referenced_columns (
    removable_id int CONSTRAINT removable_fk REFERENCES key_owner,
    retained_id int CONSTRAINT retained_fk REFERENCES key_owner
);
ALTER TABLE referenced_columns DROP COLUMN removable_id;
