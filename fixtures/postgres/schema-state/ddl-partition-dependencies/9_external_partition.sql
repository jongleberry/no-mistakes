-- The analyzed stream includes the parent declaration but excludes the external children.
CREATE TABLE IF NOT EXISTS sites (id integer) PARTITION BY LIST (id);
CREATE TABLE local_site PARTITION OF sites FOR VALUES IN (1);
CREATE TABLE retained (id integer);
ALTER TABLE sites ATTACH PARTITION external.incoming_site FOR VALUES IN (2);
ALTER TABLE sites DETACH PARTITION external.outgoing_site;
