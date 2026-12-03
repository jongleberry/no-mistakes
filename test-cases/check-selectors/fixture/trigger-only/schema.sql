CREATE FUNCTION locking_trigger_only() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  PERFORM id FROM links WHERE id = NEW.id FOR UPDATE;
  RETURN NEW;
END;
$$;
