CREATE FUNCTION mark_change() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END;
$$;
CREATE TABLE work (id integer);
CREATE TEMP TABLE work (id integer);
CREATE POLICY transient_policy ON work USING (id > 0);
CREATE TRIGGER transient_trigger AFTER INSERT ON work FOR EACH ROW
EXECUTE FUNCTION mark_change();

DISCARD ALL;

CREATE TRIGGER durable_trigger AFTER INSERT ON work FOR EACH ROW
EXECUTE FUNCTION mark_change();
CREATE POLICY durable_policy ON work USING (id > 0);
CREATE TEMP TABLE another_work (id integer);
CREATE POLICY later_policy ON another_work USING (id > 0);
CREATE TRIGGER later_trigger AFTER INSERT ON another_work FOR EACH ROW
EXECUTE FUNCTION mark_change();
