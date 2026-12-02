CREATE FUNCTION excluded_trigger() RETURNS trigger LANGUAGE plpgsql AS $body$
BEGIN
  SELECT id INTO NEW.parent_id FROM links WHERE id = NEW.id FOR UPDATE;
  RETURN NEW;
END;
$body$;
