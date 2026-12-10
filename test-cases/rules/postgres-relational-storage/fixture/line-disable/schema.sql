CREATE TABLE orders (
  id uuid PRIMARY KEY,
  owner_id uuid, -- no-mistakes-disable-line postgres-relational-storage
  note jsonb
);
