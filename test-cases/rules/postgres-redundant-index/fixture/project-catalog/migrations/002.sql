CREATE TABLE items (
  id uuid PRIMARY KEY,
  owner_id uuid NOT NULL,
  created_at timestamptz NOT NULL
);

CREATE INDEX idx_items__owner_id ON items (owner_id);
CREATE INDEX idx_items__owner_id__created_at ON items (owner_id, created_at);
