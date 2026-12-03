CREATE TABLE rémunération (état integer);
CREATE FUNCTION auditée() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END;
$$;
CREATE TRIGGER évolution AFTER UPDATE OF état ON rémunération
EXECUTE FUNCTION auditée(00042, 00042.0, 002147483648, '00042');
