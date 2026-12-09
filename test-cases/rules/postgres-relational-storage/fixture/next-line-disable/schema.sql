CREATE TABLE orders (
  id uuid PRIMARY KEY,
  -- no-mistakes-disable-next-line postgres-relational-storage
  owner_id uuid,
  note jsonb
);
