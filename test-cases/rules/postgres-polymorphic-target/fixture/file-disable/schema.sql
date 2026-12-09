-- no-mistakes-disable-file postgres-polymorphic-target
CREATE TABLE comments (
  id uuid PRIMARY KEY,
  target_type text,
  target_id uuid
);
