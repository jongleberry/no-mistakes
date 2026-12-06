CREATE TABLE argument_subject (id integer);
CREATE FUNCTION argument_audit() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END;
$$;
CREATE TRIGGER accepted AFTER INSERT ON argument_subject EXECUTE FUNCTION argument_audit('-42');
