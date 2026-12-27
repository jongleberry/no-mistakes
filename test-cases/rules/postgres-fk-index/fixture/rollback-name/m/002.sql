-- Up Migration
DROP FUNCTION one();
-- Down Migration
CREATE FUNCTION one() RETURNS integer AS $$
BEGIN
  RETURN 1;
END;
$$ LANGUAGE plpgsql;
ALTER TABLE jobs ADD COLUMN;
