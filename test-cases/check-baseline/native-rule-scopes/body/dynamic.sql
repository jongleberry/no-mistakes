CREATE FUNCTION dynamic_trigger() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  EXECUTE 'DELETE FROM ' || NEW.tablename USING NEW.id;
  RETURN NEW;
END
$$;
