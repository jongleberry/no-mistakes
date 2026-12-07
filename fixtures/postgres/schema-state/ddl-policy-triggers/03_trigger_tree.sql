CREATE FUNCTION audit_row() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END;
$$;
CREATE TABLE event_root (id integer, score integer, flag boolean) PARTITION BY RANGE (id);
CREATE TABLE event_middle PARTITION OF event_root DEFAULT PARTITION BY RANGE (id);
CREATE TABLE event_leaf PARTITION OF event_middle DEFAULT;

CREATE TRIGGER "user" AFTER UPDATE OF score ON event_root FOR ROW
WHEN (NEW.flag) EXECUTE FUNCTION audit_row('only, yes', 'O''Reilly');
COMMENT ON TRIGGER "user" ON event_root IS 'Audits changed rows';
CREATE TRIGGER "all" AFTER UPDATE ON event_root FOR EACH STATEMENT EXECUTE FUNCTION audit_row();
CREATE TRIGGER "all" AFTER UPDATE ON event_middle FOR EACH ROW EXECUTE FUNCTION audit_row();
ALTER TABLE event_root DISABLE TRIGGER "user";
ALTER TABLE ONLY event_root DISABLE TRIGGER USER;
