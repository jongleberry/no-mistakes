CREATE TABLE snapshot_notes (
  order_id uuid
);

CREATE TABLE archived_order_snapshots (
  id uuid
);

ALTER TABLE archived_order_snapshots ADD UNIQUE (id);
ALTER TABLE snapshot_notes ADD CONSTRAINT fk FOREIGN KEY (order_id) REFERENCES archived_order_snapshots (id);
