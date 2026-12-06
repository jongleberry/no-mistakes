CREATE TABLE observed (id int, payload text);
CREATE FUNCTION observe() RETURNS trigger LANGUAGE plpgsql AS $body$
BEGIN
    RETURN NEW;
END;
$body$;
CREATE TRIGGER observes_payload AFTER UPDATE OF payload ON observed
    FOR EACH ROW
    WHEN (NEW.payload = $condition$)$condition$)
    EXECUTE FUNCTION observe('quoted argument');
