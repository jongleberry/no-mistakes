-- no-mistakes-disable-file postgres-relational-storage
CREATE TABLE orders (
  id uuid PRIMARY KEY,
  owner_id uuid
);
