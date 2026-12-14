CREATE TABLE measures (id bigint PRIMARY KEY, touched_at timestamptz);
CREATE TRIGGER touch BEFORE UPDATE ON measures
FOR EACH ROW EXECUTE FUNCTION refresh_timestamp();
