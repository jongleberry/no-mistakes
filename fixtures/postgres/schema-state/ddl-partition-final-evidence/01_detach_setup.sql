CREATE TABLE external_membership_root (id int) PARTITION BY RANGE (id);
CREATE TABLE external_membership_child (id int NOT NULL);
CREATE INDEX independent_idx ON external_membership_child (id);
