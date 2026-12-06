CREATE SCHEMA historical;
CREATE TABLE historical.parent (id int);
ALTER TABLE external_child INHERIT historical.parent;
