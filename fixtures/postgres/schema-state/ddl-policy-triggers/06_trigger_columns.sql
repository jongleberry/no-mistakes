CREATE TABLE input (id integer, score integer, flag boolean);
CREATE TABLE trigger_reference (id integer);
CREATE FUNCTION perform_audit() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END;
$$;
CREATE TRIGGER update_score AFTER UPDATE OF score ON input FOR EACH ROW
EXECUTE FUNCTION perform_audit();
CREATE TRIGGER handle_flag AFTER UPDATE ON input FOR EACH ROW
WHEN (NEW.flag) EXECUTE FUNCTION perform_audit();
CREATE CONSTRAINT TRIGGER with_reference AFTER INSERT ON input FROM trigger_reference
FOR EACH ROW EXECUTE FUNCTION perform_audit();
ALTER TABLE input RENAME COLUMN score TO "Current score";
