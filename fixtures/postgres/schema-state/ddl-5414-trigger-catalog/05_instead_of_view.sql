CREATE TABLE incoming_events (payload text);
CREATE VIEW incoming_events_view AS SELECT payload FROM incoming_events;

CREATE FUNCTION store_event() RETURNS trigger LANGUAGE plpgsql AS $body$
BEGIN
    INSERT INTO incoming_events VALUES (NEW.payload);
    RETURN NEW;
END;
$body$;

CREATE TRIGGER store_incoming_event INSTEAD OF INSERT ON incoming_events_view
    FOR EACH ROW EXECUTE FUNCTION store_event();
