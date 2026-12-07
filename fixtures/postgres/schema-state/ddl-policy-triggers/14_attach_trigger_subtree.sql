CREATE TABLE attach_root (id integer) PARTITION BY RANGE (id);
CREATE TABLE attach_middle (id integer) PARTITION BY RANGE (id);
CREATE TABLE attach_leaf PARTITION OF attach_middle FOR VALUES FROM (0) TO (5);
CREATE FUNCTION attach_audit() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END;
$$;
CREATE TRIGGER existing AFTER INSERT ON attach_middle FOR EACH ROW EXECUTE FUNCTION attach_audit();
CREATE TRIGGER outer_only AFTER INSERT ON attach_root FOR EACH ROW EXECUTE FUNCTION attach_audit();
ALTER TABLE attach_leaf ENABLE REPLICA TRIGGER existing;
ALTER TABLE attach_root DISABLE TRIGGER outer_only;
ALTER TABLE attach_root ATTACH PARTITION attach_middle FOR VALUES FROM (0) TO (10);
