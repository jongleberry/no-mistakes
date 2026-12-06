CREATE TRIGGER rejected AFTER INSERT ON argument_subject EXECUTE FUNCTION argument_audit(-42);
CREATE TABLE after_invalid_trigger (id integer);
