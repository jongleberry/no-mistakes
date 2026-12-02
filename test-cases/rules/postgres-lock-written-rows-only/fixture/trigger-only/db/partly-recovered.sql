CREATE FUNCTION partly_recovered_trigger() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  PERFORM id FROM links WHERE id = NEW.id FOR SHARE;
  MOVE NEXT;
  RETURN NEW;
END;
$$;
