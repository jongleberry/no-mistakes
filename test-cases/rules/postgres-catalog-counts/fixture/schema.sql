CREATE TABLE events_cursors (id uuid);
CREATE TABLE generated_cursors (id uuid);

CREATE TABLE work (
  id uuid,
  lease_token uuid,
  lease_expires_at timestamptz,
  "generation.v2" integer
);

CREATE INDEX work_key ON work (id);

CREATE FUNCTION touch_work() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END;
$$;

CREATE TRIGGER work_touch BEFORE UPDATE ON work
  FOR EACH ROW EXECUTE FUNCTION touch_work();
