-- These statements target objects from a managed baseline outside the analyzed files.
CREATE TABLE sites (id integer) PARTITION BY LIST (id);
CREATE TABLE local_site PARTITION OF sites FOR VALUES IN (1);
CREATE TABLE legacy_site (id integer);
CREATE TABLE audit_log (
    reference_id integer REFERENCES external.referenced_site (id)
);
CREATE TABLE retained (id integer);
CREATE TRIGGER site_audit AFTER INSERT ON sites
FOR EACH ROW EXECUTE FUNCTION external.site_audit();
CREATE TABLE pending_site (id integer);
ALTER TABLE sites ATTACH PARTITION pending_site FOR VALUES IN (2);
ALTER TABLE legacy_site INHERIT external.site_parent;
