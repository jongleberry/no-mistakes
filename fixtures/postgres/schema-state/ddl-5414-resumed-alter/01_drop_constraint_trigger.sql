CREATE TABLE referenced (id int);
CREATE TABLE trigger_owner (id int);
CREATE FUNCTION emit() RETURNS trigger LANGUAGE plpgsql AS $body$
BEGIN
    RETURN NEW;
END;
$body$;
CREATE CONSTRAINT TRIGGER automatic AFTER INSERT ON trigger_owner
    FROM referenced FOR EACH ROW EXECUTE FUNCTION emit();
CREATE TRIGGER independent AFTER INSERT ON trigger_owner
    FOR EACH ROW EXECUTE FUNCTION emit();
