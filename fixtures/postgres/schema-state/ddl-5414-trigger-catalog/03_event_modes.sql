CREATE TABLE event_table ("Target Column" int);
CREATE FUNCTION observe_event() RETURNS trigger LANGUAGE plpgsql AS $body$
BEGIN
    RETURN NULL;
END;
$body$;
CREATE TRIGGER multi_event BEFORE UPDATE OF "Target Column" ON event_table
    FOR EACH ROW EXECUTE FUNCTION observe_event();
