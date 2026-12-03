-- External schema contains the relation used by the constraint trigger.
CREATE TABLE changed (id integer);
CREATE TABLE untouched (id integer);
CREATE FUNCTION handle_alarm() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END;
$$;
CREATE CONSTRAINT TRIGGER external_reference AFTER INSERT ON changed FROM external.referenced
FOR EACH ROW EXECUTE FUNCTION handle_alarm();
