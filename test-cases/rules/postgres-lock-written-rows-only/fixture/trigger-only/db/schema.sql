CREATE FUNCTION nested_trigger() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  PERFORM id FROM links WHERE id = NEW.id FOR SHARE;
  RETURN NEW;
END;
$$;
