CREATE TABLE referencing_table (remote_id integer);
ALTER TABLE referencing_table ADD CONSTRAINT external_link
    FOREIGN KEY (remote_id) REFERENCES external_reference;
