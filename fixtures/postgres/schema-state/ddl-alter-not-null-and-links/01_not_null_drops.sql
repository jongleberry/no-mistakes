CREATE TABLE named_owner (
    id int CONSTRAINT id_present NOT NULL,
    CONSTRAINT id_positive CHECK (id > 0)
);
CREATE TABLE generated_owner (id int NOT NULL);
CREATE TABLE generated_child () INHERITS (generated_owner);
CREATE TABLE unaffected (id int PRIMARY KEY);
ALTER TABLE named_owner DROP CONSTRAINT id_present;
ALTER TABLE generated_owner DROP CONSTRAINT generated_owner_id_not_null;
ALTER TABLE unaffected DROP CONSTRAINT IF EXISTS missing_constraint;
